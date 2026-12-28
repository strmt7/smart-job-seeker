"""Bounded recorded-response replay. No HTTP client, proxy, or live fallback.

This module runs in the existing controller of the zero-capability browser.
The container is the independent network boundary; Fetch only supplies recorded
responses. It does not prove all browser/broker channels are isolated.
"""
import base64
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path, PurePosixPath
import re
import time
from urllib.parse import urljoin, urlsplit, urlunsplit

MAX_BODY = 8 * 1024**2
MAX_REQUEST_BODY = 4 * 1024**2
MAX_DOCUMENT_RESPONSES = 64
MAX_ARCHIVE_READ_RESPONSES = 64
MAX_RELATED_TARGET_SAMPLES = 64
MAX_TRANSPORT_SAMPLES = 64
MAX_TOTAL = 64 * 1024**2
INTERNAL_ID = 1_000_000_000
MAX_RETIRED_SESSIONS = 4096
MAX_RETIRED_REPLIES = 512
WORKER_TARGET_TYPES = ('worker', 'shared_worker', 'service_worker')
REPLAY_TARGET_FILTER = [{'type': kind} for kind in ('page', *WORKER_TARGET_TYPES)] + [{'exclude': True}]
TRANSPORT_EVENTS = {
    'Network.webSocketCreated': ('websocket', 'requestId', 'start'),
    'Network.webSocketHandshakeResponseReceived': ('websocket', 'requestId', 'handshake'),
    'Network.webSocketFrameSent': ('websocket', 'requestId', 'frame'),
    'Network.webSocketFrameReceived': ('websocket', 'requestId', 'frame'),
    'Network.webSocketFrameError': ('websocket', 'requestId', 'error'),
    'Network.webSocketClosed': ('websocket', 'requestId', 'close'),
    'Network.webTransportCreated': ('webtransport', 'transportId', 'start'),
    'Network.webTransportConnectionEstablished': ('webtransport', 'transportId', 'established'),
    'Network.webTransportClosed': ('webtransport', 'transportId', 'close'),
}


class ReplayError(ValueError):
    pass


def public_form_outline(result):
    """Return labels/context without node value properties, link targets or handles."""
    base = {'schema': 1, 'scope': 'root_frame_accessibility_tree', 'status': 'unavailable',
            'reason': None, 'nodes': 0, 'controls': [], 'omitted_controls': 0,
            'unlabelled_controls': 0, 'omitted_texts': 0}
    nodes = result.get('nodes') if isinstance(result, dict) else None
    if not isinstance(nodes, list) or not nodes or len(nodes) > 16384:
        return {**base, 'reason': 'node_budget_or_invalid_tree'}
    base['nodes'] = len(nodes)
    by_id = {}
    for node in nodes:
        key = node.get('nodeId') if isinstance(node, dict) else None
        if (not isinstance(key, str) or not 0 < len(key) <= 128 or key in by_id
                or any(ord(c) < 32 for c in key)):
            return {**base, 'reason': 'invalid_node_identity'}
        by_id[key] = node
    roles = {'textbox', 'searchbox', 'combobox', 'listbox', 'checkbox', 'radio',
             'switch', 'spinbutton', 'slider', 'button', 'link'}
    eligible = []
    for node in nodes:
        role = node.get('role', {})
        role = role.get('value') if isinstance(role, dict) else None
        if node.get('ignored') is False and isinstance(role, str) and role in roles:
            eligible.append((role, node))
    # Question controls precede navigation links, without interpreting intent.
    eligible.sort(key=lambda item: 2 if item[0] == 'link' else 1 if item[0] == 'button' else 0)

    def text(value, limit):
        raw = value.get('value') if isinstance(value, dict) else None
        if raw is None or raw == '':
            return None
        if isinstance(raw, str):
            normalized = ' '.join(raw.split())
            try:
                if (normalized and len(normalized.encode('utf-8')) <= limit
                        and not any(ord(c) < 32 or ord(c) == 127 for c in normalized)):
                    return normalized
            except UnicodeError:
                pass
        base['omitted_texts'] += 1
        return None

    used_bytes = 0
    for position, (role, node) in enumerate(eligible):
        if position >= 256:
            base['omitted_controls'] += 1
            continue
        properties = node.get('properties', [])
        if not isinstance(properties, list) or len(properties) > 64:
            return {**base, 'status': 'unavailable', 'controls': [], 'reason': 'property_budget_or_invalid_tree'}
        flags = {'required': None, 'disabled': None}
        for key in flags:
            values = [p.get('value', {}).get('value') for p in properties if isinstance(p, dict)
                      and p.get('name') == key and isinstance(p.get('value'), dict)]
            if values and all(type(v) is bool for v in values) and all(v == values[0] for v in values):
                flags[key] = values[0]
        context, visited, parent = [], {node['nodeId']}, node.get('parentId')
        incomplete = False
        for _ in range(64):
            if parent is None or len(context) == 3:
                break
            if not isinstance(parent, str) or parent in visited or parent not in by_id:
                incomplete = True
                break
            visited.add(parent)
            ancestor = by_id[parent]
            ancestor_role = ancestor.get('role', {})
            if isinstance(ancestor_role, dict) and ancestor_role.get('value') in ('group', 'radiogroup', 'form'):
                label = text(ancestor.get('name'), 400)
                if label and label not in context:
                    context.append(label)
            parent = ancestor.get('parentId')
        else:
            incomplete = True
        item = {'number': len(base['controls']) + 1, 'role': role,
                'label': text(node.get('name'), 400), 'description': text(node.get('description'), 600),
                'context': list(reversed(context)), 'context_incomplete': incomplete, **flags}
        size = len(json.dumps(item, ensure_ascii=False, separators=(',', ':')).encode('utf-8'))
        if used_bytes + size > 65536:
            base['omitted_controls'] += 1
            continue
        used_bytes += size
        base['unlabelled_controls'] += item['label'] is None
        base['controls'].append(item)
    partial = (base['omitted_controls'] or base['unlabelled_controls'] or base['omitted_texts']
               or any(c['context_incomplete'] for c in base['controls']))
    return {**base, 'status': 'partial' if partial else 'observed'}


def relative(value):
    """Validate a replay inventory member path.

    Args:
        value: Recorded relative path string.

    Returns:
        Validated relative PurePosixPath.

    Raises:
        ReplayError: Path fails the existing inventory policy.
    """
    if (not isinstance(value, str) or not value or len(value) > 512
            or re.search(r'[\\:*?"<>|\x00-\x1f]', value)):
        raise ReplayError('invalid_replay_path')
    parts = value.split('/')
    if any(not part or part in ('.', '..') or part.endswith(('.', ' '))
           or re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\..*)?', part)
           for part in parts):
        raise ReplayError('invalid_replay_path')
    return PurePosixPath(*parts)


def request_url(value):
    """Normalize a recorded public request URL for replay identity.

    Args:
        value: Captured request URL.

    Returns:
        Admitted canonical request URL without a fragment.

    Raises:
        ReplayError: URL fails the existing replay policy.
    """
    if not isinstance(value, str) or len(value) > 8192 or any(ord(c) < 33 for c in value):
        raise ReplayError('invalid_replay_url')
    try:
        parsed = urlsplit(value)
        if (parsed.scheme != 'https' or not parsed.hostname or parsed.username is not None
                or parsed.password is not None or parsed.port not in (None, 443)):
            raise ReplayError('invalid_replay_url')
        # Captures supply the browser's canonical URL, including query ordering.
        # Fragments never form part of an HTTP request/cache identity.
        return urlunsplit((parsed.scheme, parsed.netloc, parsed.path or '/', parsed.query, ''))
    except ValueError:
        raise ReplayError('invalid_replay_url') from None


def sha(value):
    """Check that a supplied digest has the expected SHA-256 representation.

    Args:
        value: Potential recorded digest.

    Returns:
        True for the expected lowercase digest form.
    """
    return isinstance(value, str) and re.fullmatch('[a-f0-9]{64}', value) is not None


def protocol_id(value):
    """Check a bounded recorded protocol identity.

    Args:
        value: Potential protocol identifier.

    Returns:
        True for a valid bounded identifier.
    """
    return (isinstance(value, str) and 0 < len(value) <= 512
            and all(ord(c) >= 32 and ord(c) != 127 for c in value))


def identity_digest(value):
    """Return a digest for an admitted protocol identity rather than retaining its raw text.

    Args:
        value: Protocol identifier.

    Returns:
        SHA-256 text or None if not representable.
    """
    if not protocol_id(value):
        return None
    try:
        return hashlib.sha256(value.encode('utf-8')).hexdigest()
    except UnicodeError:
        return None


def document_response_receipt(session, params, request, status, body_sha256):
    """Construct scoped response evidence for a recorded document request.

    Args:
        session: Recorded browser session identity.
        params: Related protocol event fields.
        request: Captured request metadata.
        status: Recorded response status.
        body_sha256: Recorded response-body fingerprint.

    Returns:
        Receipt of matching scoped identities and recorded response evidence, or None when required identities are unavailable.

    Raises:
        ReplayError: Request URL cannot be identified under policy.
    """
    frame, network = params.get('frameId'), params.get('networkId')
    fetch, previous = params['requestId'], params.get('redirectedRequestId')
    if (not protocol_id(frame) or not protocol_id(session) or not protocol_id(fetch)
            or 'redirectedRequestId' in params and not protocol_id(previous)):
        return None
    url = request_url(request['url'])
    parsed = urlsplit(url)
    origin = f'{parsed.scheme}://{parsed.netloc}'

    def fetch_digest(identifier):
        scope = json.dumps([session, identifier], separators=(',', ':'))
        return hashlib.sha256(scope.encode('ascii')).hexdigest()

    return {'frame': frame, 'network_request': network if protocol_id(network) else None,
            'status': status, 'body_sha256': body_sha256,
            'url_sha256': hashlib.sha256(url.encode('utf-8')).hexdigest(),
            'origin_sha256': hashlib.sha256(origin.encode('utf-8')).hexdigest(),
            'fetch_request_sha256': fetch_digest(fetch),
            'redirected_from_fetch_sha256': fetch_digest(previous) if previous is not None else None,
            'bodyless_get': request.get('method') == 'GET' and not request.get('hasPostData')
                            and 'postData' not in request and 'postDataEntries' not in request,
            'redirected': 'redirectedRequestId' in params}


def public_origin(value):
    """Validate the recorded public origin representation.

    Args:
        value: Recorded origin text.

    Returns:
        Original admitted origin string.

    Raises:
        ReplayError: Origin does not match the required representation.
    """
    if not isinstance(value, str) or len(value) > 1024:
        raise ReplayError('invalid_public_request_origin')
    url = request_url(value + '/')
    parsed = urlsplit(url)
    if (not value.isascii() or any(ord(c) == 127 for c in value) or parsed.port is not None
            or parsed.netloc != parsed.hostname or value != 'https://' + parsed.netloc
            or parsed.path != '/' or parsed.query or parsed.fragment):
        raise ReplayError('invalid_public_request_origin')
    return value


class FetchPreloads(HTMLParser):
    """Project unambiguous head declarations; never fetch or inspect form values."""
    def __init__(self, url):
        """Initialize the bounded recorded-document preload observer.

        Args:
            url: Original document URL.

        Returns:
            None; initializes parser and observation state.
        """
        super().__init__(convert_charrefs=True)
        self.base, self.base_seen = url, False
        self.in_head, self.head_seen, self.inert = False, False, 0
        self.urls, self.bytes = set(), 0

    def handle_starttag(self, tag, attrs):
        """Observe relevant head declarations without loading any resource.

        Args:
            tag: Parsed HTML tag.
            attrs: Parsed attribute pairs.

        Returns:
            None; records only eligible bounded declarations.
        """
        if tag == 'body':
            self.in_head, self.head_seen = False, True
            return
        if tag == 'head' and not self.head_seen:
            self.in_head = self.head_seen = True
        if not self.in_head:
            return
        if tag in ('template', 'noscript'):
            self.inert += 1
        if self.inert or tag not in ('link', 'base'):
            return
        values = dict(attrs)
        if len(values) != len(attrs):
            if tag == 'base': self.base, self.base_seen = None, True
            return
        href = values.get('href')
        if not isinstance(href, str) or not href or len(href) > 4096:
            return
        try:
            url = request_url(urljoin(self.base or '', href))
        except ReplayError:
            if tag == 'base' and not self.base_seen: self.base, self.base_seen = None, True
            return
        if tag == 'base' and not self.base_seen:
            self.base, self.base_seen = url, True
            return
        mime = values.get('type') or ''
        if ('preload' not in (values.get('rel') or '').lower().split() or (values.get('as') or '').lower() != 'fetch'
                or mime and not (mime.split(';')[0].strip().lower() == 'application/json'
                                or mime.split(';')[0].strip().lower().startswith('application/') and mime.split(';')[0].strip().lower().endswith('+json'))):
            return
        if url not in self.urls and len(self.urls) < 128 and self.bytes + len(url.encode()) <= 128 * 1024:
            self.urls.add(url); self.bytes += len(url.encode())

    def handle_endtag(self, tag):
        """Update the observer when an enclosing HTML region ends.

        Args:
            tag: Parsed HTML closing tag.

        Returns:
            None; updates parser state.
        """
        if tag in ('template', 'noscript') and self.inert: self.inert -= 1
        if tag == 'head': self.in_head = False


ASSET_TYPES = {'Script':'script','Stylesheet':'stylesheet','Font':'font','Image':'image',
               'Fetch':'json','XHR':'json','Manifest':'manifest'}


def anonymous_asset_get(request):
    """Proven native anonymous GET headers; MIME never establishes scope."""
    headers = request.get('headers')
    if (request.get('method') != 'GET'
            or request.get('hasPostData') or 'postData' in request or 'postDataEntries' in request
            or not isinstance(headers, dict) or not 1 <= len(headers) <= 128):
        return False
    names = []
    for key, value in headers.items():
        if (not isinstance(key, str) or not re.fullmatch(r"[!#$%&'*+.^_`|~0-9A-Za-z-]{1,256}", key)
                or not isinstance(value, str) or len(value) > 8192
                or any(ord(c) < 32 or ord(c) == 127 for c in value)):
            return False
        names.append(key.lower())
    return (len(names) == len(set(names)) and not set(names) & {
        'origin', 'cookie', 'authorization', 'proxy-authorization',
        'access-control-request-headers', 'access-control-request-method',
        'content-length', 'transfer-encoding', 'content-type'})


def origin_absent_stylesheet(request, resource_type):
    """Classify an eligible anonymous captured stylesheet request.

    Args:
        request: Captured request metadata.
        resource_type: Reported resource kind.

    Returns:
        True only when the existing stylesheet and anonymous-request policy matches.
    """
    return resource_type == 'Stylesheet' and anonymous_asset_get(request)


def has_raster_image_signature(prefix):
    # WHATWG MIME Sniffing image patterns, shared with rehearsal_capture.rs.
    """Check the bounded prefix for a supported raster format signature.

    Args:
        prefix: Recorded body prefix bytes.

    Returns:
        True when a recognized raster signature is present.
    """
    return prefix.startswith((b'\0\0\x01\0', b'\0\0\x02\0', b'BM', b'GIF87a', b'GIF89a',
                              b'\x89PNG\r\n\x1a\n', b'\xff\xd8\xff')) or (
        prefix.startswith(b'RIFF') and prefix[8:14] == b'WEBPVP')


def asset_mime_allowed(kind, mime, body_prefix):
    """Check captured asset media type against its expected resource kind.

    Args:
        kind: Recorded resource kind.
        mime: Captured media type.
        body_prefix: Bounded recorded body prefix.

    Returns:
        True for a matching admitted media type.
    """
    token=r"[!#$%&'*+.^_`|~0-9A-Za-z-]+"
    if len(mime)>256 or not re.fullmatch(token+'/'+token,mime) or '*' in mime.split('/'):
        return False
    if kind=='script':return mime in ('text/javascript','application/javascript','text/ecmascript','application/ecmascript','application/x-javascript')
    if kind=='stylesheet':return mime=='text/css'
    if kind=='font':return mime.startswith('font/') or mime in ('application/font-woff','application/font-sfnt','application/vnd.ms-fontobject','application/x-font-ttf','application/octet-stream')
    if kind == 'image':
        return mime.startswith('image/') or (
            mime == 'application/octet-stream' and has_raster_image_signature(body_prefix))
    return kind in ('json','manifest') and (mime=='application/json' or mime.startswith('application/') and mime.endswith('+json'))


def public_document_accept(value):
    """Check the recorded public document Accept value against its bounded representation policy.

    Args:
        value: Captured Accept header string.

    Returns:
        True when the accepted representation is valid.
    """
    token = lambda text: bool(re.fullmatch(r"[!#$%&'*+.^_`|~0-9A-Za-z-]{1,128}", text))
    if (not isinstance(value, str) or not 1 <= len(value) <= 1024 or value.strip() != value
            or not value.isascii() or any(ord(c) < 32 or ord(c) == 127 for c in value)):
        return False
    ranges = value.split(',')
    if len(ranges) > 32:
        return False
    for part in ranges:
        parts = part.strip().split(';')
        media = parts[0].strip().split('/')
        if len(media) != 2 or not all(token(item) for item in media):
            return False
        for parameter in parts[1:]:
            pair = parameter.strip().split('=', 1)
            if len(pair) != 2 or not all(token(item) for item in pair):
                return False
    return True


def variants_disjoint(left, right):
    """Check whether two recorded variants are distinguishable by their retained request evidence.

    Args:
        left: First recorded response variant.
        right: Second recorded response variant.

    Returns:
        True when a recorded discriminator separates the variants.
    """
    def origin(item):
        return item.get('request_origin', '' if item.get('request_origin_absent') else None)
    def kind(item):
        return item.get('request_origin_absent_asset') or ('stylesheet' if item.get('request_origin_absent_stylesheet') else 'document' if item.get('request_origin_absent') else None)
    a,b=origin(left),origin(right)
    if a is not None and b is not None and a!=b:return True
    a,b=kind(left),kind(right)
    if a is not None and b is not None and a!=b:return True
    a,b=left.get('request_accept'),right.get('request_accept')
    return a is not None and b is not None and a!=b


class Archive:
    def __init__(self, root, name, files, entry):
        """Load and validate the finite recorded response archive.

        Args:
            root: Existing owned archive root.
            name: Recorded manifest member name.
            files: Expected file digest inventory.
            entry: Original recorded entry identity.

        Returns:
            None; initializes verified recorded response metadata.

        Raises:
            ReplayError: Archive inventory or manifest is inconsistent.
        """
        self.root = Path(root)
        name = str(relative(name))
        if name not in files:
            raise ReplayError('replay_manifest_not_in_inventory')
        with (self.root / name).open('rb') as stream:
            data = stream.read(1024**2+1)
        if len(data) > 1024**2 or hashlib.sha256(data).hexdigest() != files[name]:
            raise ReplayError('replay_manifest_changed')
        self.manifest_sha256 = hashlib.sha256(data).hexdigest()
        def unique(pairs):
            result = {}
            for key, item in pairs:
                if key in result:
                    raise ReplayError('duplicate_replay_json_key')
                result[key] = item
            return result
        try:
            value = json.loads(data, object_pairs_hook=unique)
        except (RecursionError, UnicodeDecodeError, json.JSONDecodeError):
            raise ReplayError('invalid_replay_json') from None
        if (not isinstance(value, dict) or set(value) != {'schema', 'body_representation', 'entry_url', 'resources'}
                or type(value['schema']) is not int or value['schema'] not in (1,2,3)
                or value['body_representation'] != 'decoded_http'
                or not isinstance(value['resources'], list) or not 1 <= len(value['resources']) <= 512):
            raise ReplayError('invalid_replay_manifest')
        self.schema = value['schema']
        self.entry_url = value['entry_url']
        if not isinstance(self.entry_url,str) or len(self.entry_url)>4096:
            raise ReplayError('invalid_replay_entry')
        initial = request_url(self.entry_url)
        self.resources = {}
        total, checked = 0, {}
        required = {'url', 'method', 'request_body_sha256', 'status', 'headers', 'body_file', 'body_sha256'}
        for item in value['resources']:
            if (not isinstance(item, dict) or not required.issubset(item)
                    or set(item) - required - {'request_origin_absent', 'request_origin', 'request_preflight_absent', 'request_origin_absent_stylesheet', 'request_origin_absent_asset', 'request_accept', 'request_x_requested_with_absent'} or not isinstance(item['method'], str)
                    or not re.fullmatch('[A-Z]{1,32}', item['method'])
                    or item['method'] in ('CONNECT', 'TRACE') or not sha(item['request_body_sha256'])
                    or type(item['status']) is not int or not 200 <= item['status'] <= 599 or item['status'] in (206,304)):
                raise ReplayError('invalid_replay_resource')
            url = request_url(item['url'])
            if url != item['url']:
                raise ReplayError('noncanonical_replay_resource_url')
            body_file = str(relative(item['body_file']))
            if body_file not in files or not sha(item['body_sha256']) or item['body_sha256'] != files[body_file]:
                raise ReplayError('replay_body_not_in_inventory')
            if body_file not in checked:
                body = self.body(body_file, item['body_sha256'])
                checked[body_file] = (len(body), body[:14])
                total += len(body)
                del body
                if total > MAX_TOTAL:
                    raise ReplayError('replay_body_budget_exceeded')
            body_length, body_prefix = checked[body_file]
            if ((item['status'] in (204, 205) or item['method'] == 'HEAD') and body_length
                    or item['method'] in ('GET', 'HEAD') and item['request_body_sha256'] != hashlib.sha256(b'').hexdigest()):
                raise ReplayError('invalid_replay_empty_body')
            headers = item['headers']
            if not isinstance(headers, list) or len(headers) > 128:
                raise ReplayError('invalid_replay_headers')
            normalized, names, head_length = [], set(), None
            for header in headers:
                if (not isinstance(header, dict) or set(header) != {'name', 'value'}
                        or not isinstance(header['name'], str) or not re.fullmatch(r"[!#$%&'*+.^_`|~0-9A-Za-z-]{1,256}", header['name'])
                        or not isinstance(header['value'], str) or len(header['value']) > 8192
                        or any(ord(c) < 32 or ord(c) == 127 for c in header['value'])):
                    raise ReplayError('invalid_replay_headers')
                key = header['name'].lower()
                if key in names or key in ('set-cookie', 'set-cookie2', 'authorization', 'proxy-authorization', 'www-authenticate', 'proxy-authenticate'):
                    raise ReplayError('credential_or_duplicate_replay_header')
                names.add(key)
                if item['method'] == 'HEAD' and key == 'content-length':
                    head_value = header['value'].strip()
                    if not re.fullmatch('[0-9]{1,20}', head_value) or int(head_value) > 2**63-1:
                        raise ReplayError('invalid_replay_headers')
                    head_length = head_value
                if key not in ('content-length', 'content-encoding', 'transfer-encoding', 'connection', 'keep-alive', 'trailer', 'upgrade'):
                    normalized.append(header)
            normalized.append({'name': 'Content-Length', 'value': head_length if head_length is not None else str(body_length)})
            vary = next((h['value'] for h in normalized if h['name'].lower() == 'vary'), None)
            fields = {v.strip().lower() for v in vary.split(',')} if vary is not None else set()
            bound_origin = item.get('request_origin_absent') is True
            accept_bound = public_document_accept(item.get('request_accept'))
            requested_with_absent = item.get('request_x_requested_with_absent') is True
            document_variant = accept_bound or requested_with_absent
            if (('request_accept' in item and not accept_bound)
                    or ('accept' in fields) != accept_bound
                    or ('x-requested-with' in fields) != requested_with_absent
                    or 'request_x_requested_with_absent' in item and not requested_with_absent
                    or document_variant and (not bound_origin or item['method'] != 'GET'
                        or item['request_body_sha256'] != hashlib.sha256(b'').hexdigest()
                        or not (item['status'] in (301, 302, 303, 307, 308) or any(
                            h['name'].lower() == 'content-type' and h['value'].split(';')[0].strip().lower()
                            in ('text/html', 'application/xhtml+xml') for h in normalized)))):
                raise ReplayError('unbound_replay_variant')
            absent_style = item.get('request_origin_absent_stylesheet') is True
            absent_asset = item.get('request_origin_absent_asset')
            if 'request_origin_absent_asset' in item:
                mime=[h['value'].split(';')[0].strip().lower() for h in normalized if h['name'].lower()=='content-type']
                if (self.schema!=3 or not isinstance(absent_asset,str) or absent_asset not in ASSET_TYPES.values()
                        or absent_style or document_variant or not bound_origin or item['method']!='GET'
                        or item['request_body_sha256']!=hashlib.sha256(b'').hexdigest()
                        or not (item['status'] in (301,302,303,307,308) or len(mime)==1 and asset_mime_allowed(absent_asset,mime[0],body_prefix))):
                    raise ReplayError('unbound_replay_variant')
            if 'request_origin_absent_stylesheet' in item and not absent_style:
                raise ReplayError('unbound_replay_variant')
            if absent_style and (not bound_origin or item['method'] != 'GET' or not (
                    item['status'] in (301, 302, 303, 307, 308) or any(
                        h['name'].lower() == 'content-type' and h['value'].split(';')[0].strip().lower() == 'text/css'
                        for h in normalized))):
                raise ReplayError('unbound_replay_variant')
            explicit_origin = item.get('request_origin')
            if 'request_origin' in item:
                public_origin(explicit_origin)
                if bound_origin or item['method'] != 'GET':
                    raise ReplayError('unbound_replay_variant')
            preflight_fields = {'access-control-request-headers', 'access-control-request-method'}
            preflight_bound = item.get('request_preflight_absent') is True
            if (bool(fields & preflight_fields) != preflight_bound
                    or 'request_preflight_absent' in item and not preflight_bound
                    or preflight_bound and item['method'] != 'GET'):
                raise ReplayError('unbound_replay_variant')
            if (fields - {'accept-encoding', 'origin', 'accept', 'x-requested-with'} - preflight_fields or ('origin' in fields and not (bound_origin or explicit_origin))
                    or bound_origin and 'origin' not in fields and not (absent_style or absent_asset or document_variant)
                    or 'request_origin_absent' in item and not bound_origin
                    or bound_origin and (item['method'] != 'GET' or not (absent_style or absent_asset) and not (document_variant and item['status'] in (301, 302, 303, 307, 308)) and not any(
                        h['name'].lower() == 'content-type' and h['value'].split(';')[0].strip().lower() in ('text/html', 'application/xhtml+xml')
                        for h in normalized))):
                raise ReplayError('unbound_replay_variant')
            key = (item['method'], url, item['request_body_sha256'])
            candidates=self.resources.setdefault(key,[])
            candidate={**item,'headers':normalized}
            if candidates and (self.schema==1 or len(candidates)>=8 or any(not variants_disjoint(other,candidate) for other in candidates)):
                raise ReplayError('ambiguous_replay_resource')
            candidates.append(candidate)
        self.document_origins = set()
        documents=[]
        for item in (item for group in self.resources.values() for item in group):
            if item['method']!='GET' or not 200<=item['status']<300 or item.get('request_origin_absent_stylesheet') or item.get('request_origin_absent_asset'):
                continue
            if not any(h['name'].lower() == 'content-type' and h['value'].split(';')[0].strip().lower()
                       in ('text/html', 'application/xhtml+xml') for h in item['headers']):
                continue
            documents.append(item)
            try:
                self.document_origins.add(public_origin('https://' + urlsplit(item['url']).netloc))
            except ReplayError:
                # A legacy representation may still replay even when its origin
                # is ineligible for the new anonymous CORS collection path.
                continue
        self.fetch_preloads = set()
        self.preload_projection_failures = 0
        preload_bytes = 0
        for item in documents:
            if item['method'] != 'GET' or not any(h['name'].lower() == 'content-type' and h['value'].split(';')[0].strip().lower() == 'text/html' for h in item['headers']):
                continue
            parser = FetchPreloads(item['url'])
            try:
                parser.feed(self.body(item['body_file'], item['body_sha256']).decode('utf-8-sig'))
            except (UnicodeError, ValueError, AssertionError):
                self.preload_projection_failures += 1
                continue
            for url in sorted(parser.urls):
                size = len(url.encode())
                if url not in self.fetch_preloads and len(self.fetch_preloads) < 128 and preload_bytes + size <= 128 * 1024:
                    self.fetch_preloads.add(url); preload_bytes += size
        entries=[item for item in self.resources.get(('GET',initial,hashlib.sha256(b'').hexdigest()),[]) if item['body_file']==entry]
        first=entries[0] if len(entries)==1 else None
        if (not first or first['body_file'] != entry or not 200 <= first['status'] < 300
                or not any(h['name'].lower() == 'content-type' and h['value'].split(';')[0].lower() in ('text/html', 'application/xhtml+xml') for h in first['headers'])):
            raise ReplayError('invalid_replay_entry')
        self.entry_document_sha256s = frozenset(item['body_sha256'] for item in documents
                                                 if item['url'] == initial)

    def body(self, name, expected):
        """Read and verify one bounded archived response body.

        Args:
            name: Recorded body member name.
            expected: Expected body digest.

        Returns:
            Exact verified body bytes.

        Raises:
            ReplayError: Body identity or size is invalid.
        """
        path = self.root.joinpath(*relative(name).parts)
        if path.is_symlink() or not path.resolve().is_relative_to(self.root.resolve()) or path.stat().st_size > MAX_BODY:
            raise ReplayError('replay_body_budget_exceeded')
        with path.open('rb') as stream:
            data = stream.read(MAX_BODY + 1)
        if len(data) > MAX_BODY or hashlib.sha256(data).hexdigest() != expected:
            raise ReplayError('replay_body_changed')
        return data

    def response(self, request, resource_type=None):
        """Resolve one captured request against eligible recorded archive responses.

        Args:
            request: Observed request metadata.
            resource_type: Optional observed resource kind.

        Returns:
            Pair of matching recorded response and absent reason, or None response and explicit refusal reason.

        Raises:
            ReplayError: Invalid retained archive identity.
        """
        method = request.get('method')
        if not isinstance(method, str) or not re.fullmatch('[A-Z]{1,32}', method):
            return None, 'unsupported_method'
        try:
            url = request_url(request.get('url'))
        except ReplayError:
            return None, 'unsupported_url'
        headers = request.get('headers', {})
        content_type = next((v for k, v in headers.items() if str(k).lower() == 'content-type'), '') if isinstance(headers, dict) else ''
        if (not isinstance(headers, dict) or not isinstance(content_type, str)
                or content_type.lower().startswith('multipart/')):
            return None, 'opaque_request_body'
        # CDP can include both a UTF-8 convenience string and byte entries.
        # Only complete, bounded byte entries are usable; file omissions and
        # multipart payloads are never reconstructed or guessed.
        data = None
        if 'postDataEntries' in request:
            entries = request['postDataEntries']
            if not isinstance(entries, list) or not 1 <= len(entries) <= 256:
                return None, 'opaque_request_body'
            pieces, size = [], 0
            for entry in entries:
                if (not isinstance(entry, dict) or set(entry) != {'bytes'}
                        or not isinstance(entry['bytes'], str) or len(entry['bytes']) > (MAX_REQUEST_BODY+2)//3*4):
                    return None, 'opaque_request_body'
                try:
                    piece = base64.b64decode(entry['bytes'], validate=True)
                except (ValueError, UnicodeEncodeError):
                    return None, 'opaque_request_body'
                size += len(piece)
                if size > MAX_REQUEST_BODY:
                    return None, 'opaque_request_body'
                pieces.append(piece)
            data = b''.join(pieces)
        if 'postData' in request:
            post = request['postData']
            if not isinstance(post, str) or len(post) > MAX_REQUEST_BODY:
                return None, 'opaque_request_body'
            try:
                text_data = post.encode('utf-8')
            except UnicodeEncodeError:
                return None, 'opaque_request_body'
            if len(text_data) > MAX_REQUEST_BODY or data is not None and data != text_data:
                return None, 'opaque_request_body'
            data = text_data
        if data is None:
            if request.get('hasPostData'):
                return None, 'opaque_request_body'
            data = b''
        candidates = self.resources.get((method,url,hashlib.sha256(data).hexdigest()),[])
        if not candidates:
            return None,'response_not_recorded'
        if len(candidates)>1:
            names=[str(key).lower() for key in headers]
            if any(name in names for name in ('cookie','authorization','proxy-authorization')):
                return None,'credential_variant_not_recorded'
            if request.get('hasPostData') or 'postData' in request or 'postDataEntries' in request:
                return None,'opaque_request_body'
        matched=[]; reasons=[]
        for item in candidates:
            reason=self.match_variant(item,request,resource_type,method,headers,url in self.fetch_preloads)
            if reason is None:matched.append(item)
            else:reasons.append(reason)
        if len(matched)!=1:
            return None, ('ambiguous_replay_resource' if matched else reasons[0] if len(candidates)==1 else 'request_variant_not_recorded')
        item=matched[0]
        return {'responseCode':item['status'],'responseHeaders':item['headers'],
                'archive_body_sha256':item['body_sha256'],
                'body':base64.b64encode(self.body(item['body_file'],item['body_sha256'])).decode('ascii')},'recorded_response'

    @staticmethod
    def match_variant(item,request,resource_type,method,headers,fetch_preload=False):
        """Check whether a recorded response variant matches the current observed request evidence.

        Args:
            item: Recorded response variant.
            request: Observed request.
            resource_type: Observed resource kind.
            method: Observed method.
            headers: Normalized observed request headers.
            fetch_preload: Whether the existing preload observation applies.

        Returns:
            None for a matching variant, otherwise the recorded mismatch reason.
        """
        if item.get('request_origin') or item.get('request_origin_absent') or item.get('request_preflight_absent'):
            names = [key.lower() for key in headers if isinstance(key, str)]
            if (len(headers) > 128 or len(names) != len(headers) or len(set(names)) != len(names)
                    or any(not re.fullmatch(r"[!#$%&'*+.^_`|~0-9A-Za-z-]{1,256}", key)
                           or not isinstance(value, str) or len(value) > 8192
                           or any(ord(c) < 32 or ord(c) == 127 for c in value) for key, value in headers.items())):
                return 'origin_variant_not_recorded'
            if item.get('request_origin') and [value for key, value in headers.items() if key.lower() == 'origin'] != [item['request_origin']]:
                return 'origin_variant_not_recorded'
            if item.get('request_accept') or item.get('request_x_requested_with_absent'):
                if resource_type != 'Document' or method != 'GET':
                    return 'document_variant_not_recorded'
                if request.get('hasPostData') or 'postData' in request or 'postDataEntries' in request:
                    return 'document_body_variant_not_recorded'
                if any(name in names for name in ('cookie', 'authorization', 'proxy-authorization',
                            'content-length', 'transfer-encoding', 'content-type', 'access-control-request-headers',
                            'access-control-request-method')):
                    return 'document_headers_variant_not_recorded'
                if item.get('request_accept') and [value for key, value in headers.items()
                        if key.lower() == 'accept'] != [item['request_accept']]:
                    return 'document_accept_variant_not_recorded'
                if item.get('request_x_requested_with_absent') and 'x-requested-with' in names:
                    return 'document_requested_with_variant_not_recorded'
            if item.get('request_origin_absent_stylesheet') and not origin_absent_stylesheet(request, resource_type):
                return 'origin_variant_not_recorded'
            observed_kind=ASSET_TYPES.get(resource_type) or ('json' if resource_type=='Other' and fetch_preload else None)
            if item.get('request_origin_absent_asset') and (observed_kind!=item['request_origin_absent_asset'] or not anonymous_asset_get(request)):
                return 'asset_variant_not_recorded'
            if item.get('request_origin_absent') and not (item.get('request_origin_absent_stylesheet') or item.get('request_origin_absent_asset')) and (resource_type != 'Document' or 'origin' in names):
                return 'origin_variant_not_recorded'
            # Fetch adds these forbidden headers to OPTIONS preflights, not GET.
            # Explicit or malformed evidence still refuses the recorded variant.
            if item.get('request_preflight_absent') and any(name in names for name in
                    ('access-control-request-headers', 'access-control-request-method')):
                return 'preflight_variant_not_recorded'
        return None


class ReplayTargetLifecycle:
    """Track related pages and workers in the verified native browser context."""

    def __init__(self, root, inventory, elapsed):
        """Initialize native target lifecycle observations against the verified initial root inventory.

        Args:
            root: Root target identity.
            inventory: Initial target census.
            elapsed: Initial observation time in milliseconds.

        Returns:
            None; records baseline and bounded observations.

        Raises:
            ReplayError: Initial root or target inventory is invalid.
        """
        baseline = self.target_inventory(inventory)
        if root not in baseline or baseline[root]['type'] != 'page':
            raise ReplayError('replay_root_page_unverified')
        self.root, self.context = root, baseline[root]['browserContextId']
        self.baseline = frozenset(target for target, info in baseline.items() if info['type'] == 'page')
        self.observations = {'page': {}, 'worker': {}}
        self.omitted = {'page': 0, 'worker': 0}
        self.incomplete = set()
        for info in baseline.values():
            if info['type'] in WORKER_TARGET_TYPES:
                self.opened(info, elapsed, {}, initial=True)

    @staticmethod
    def target_inventory(inventory):
        """Validate and index a bounded native target census.

        Args:
            inventory: Current observed targets.

        Returns:
            Mapping of target identity to observed metadata.

        Raises:
            ReplayError: Target census is invalid or ambiguous.
        """
        if not isinstance(inventory, list) or not 0 < len(inventory) <= 128:
            raise ReplayError('invalid_replay_target_inventory')
        targets = {}
        for info in inventory:
            if (not isinstance(info, dict) or info.get('type') not in ('page', *WORKER_TARGET_TYPES)
                    or not protocol_id(info.get('targetId')) or info['targetId'] in targets
                    or info['type'] == 'page' and not protocol_id(info.get('browserContextId'))):
                raise ReplayError('invalid_replay_target_inventory')
            targets[info['targetId']] = info
        return targets

    def opened(self, info, elapsed, targets, initial=False):
        """Record an eligible new replay-context page or worker observation.

        Args:
            info: Observed target metadata.
            elapsed: Observation time in milliseconds.
            targets: Known current target binding state.
            initial: Whether seen in the initial census.

        Returns:
            None; retains bounded observations or incomplete state.
        """
        if not isinstance(info, dict) or not protocol_id(info.get('type')):
            self.incomplete.update(self.observations)
            return
        kind = info['type']
        if kind not in ('page', *WORKER_TARGET_TYPES):
            return
        group = 'page' if kind == 'page' else 'worker'
        samples = self.observations[group]
        target, context = info.get('targetId'), info.get('browserContextId')
        target_digest = identity_digest(target)
        if target_digest is None or not protocol_id(context):
            self.incomplete.add(group)
            return
        if context != self.context or target in self.baseline or target in samples:
            return
        if len(samples) >= MAX_RELATED_TARGET_SAMPLES:
            self.omitted[group] += 1
            return
        if group == 'page':
            opener = info.get('openerId')
            known_opener = protocol_id(opener) and (opener == self.root or opener in samples)
            samples[target] = {'target_sha256': target_digest, 'opener_sha256': identity_digest(opener),
                               'scope': 'observed_opener' if known_opener else 'replay_browser_context',
                               'opened_ms': elapsed, 'closed_ms': None,
                               'interception_bound': targets.get(target, {}).get('ready') is True}
        else:
            # Worker targets can appear without a child interceptor session.
            # The observation records native lifetime, never request coverage.
            samples[target] = {'target_sha256': target_digest, 'target_type': kind,
                               'first_observed_ms': elapsed, 'closed_ms': None,
                               'observed_at_initial_census': initial}

    def closed(self, target, elapsed):
        """Record closure time for an observed owned target.

        Args:
            target: Observed target identity.
            elapsed: Observation time in milliseconds.

        Returns:
            None; updates matching open observation or incomplete state.
        """
        if not protocol_id(target) or target == self.root:
            self.incomplete.update(self.observations)
            return
        for samples in self.observations.values():
            observation = samples.get(target)
            if observation is not None and observation['closed_ms'] is None:
                observation['closed_ms'] = elapsed

    def bound(self, target):
        """Mark an observed page as having an established replay binding.

        Args:
            target: Observed page target identity.

        Returns:
            None; updates matching page observation.
        """
        page = self.observations['page'].get(target)
        if page is not None:
            page['interception_bound'] = True

    def reconcile(self, inventory):
        """Compare recorded target lifetimes with a fresh native census.

        Args:
            inventory: Current native target census.

        Returns:
            None; retains differences as incomplete observation.

        Raises:
            ReplayError: Invalid current census.
        """
        targets = self.target_inventory(inventory)
        live = {'page': set(), 'worker': set()}
        for target, info in targets.items():
            group = 'page' if info['type'] == 'page' else 'worker'
            context = info.get('browserContextId')
            if not protocol_id(context):
                self.incomplete.add(group)
            elif context == self.context and target not in self.baseline:
                live[group].add(target)
                sample = self.observations[group].get(target)
                if group == 'worker' and sample is not None and sample['target_type'] != info['type']:
                    self.incomplete.add(group)
        root = targets.get(self.root, {})
        if root.get('type') != 'page' or root.get('browserContextId') != self.context:
            self.incomplete.update(self.observations)
        for group, samples in self.observations.items():
            recorded_open = {target for target, sample in samples.items() if sample['closed_ms'] is None}
            if live[group] != recorded_open:
                self.incomplete.add(group)

    def report(self, group):
        """Summarize one bounded target-lifecycle observation group.

        Args:
            group: Page or worker observation group.

        Returns:
            Observation status, counts, omissions and scoped retained samples.
        """
        samples, omitted = self.observations[group], self.omitted[group]
        closed = sum(sample['closed_ms'] is not None for sample in samples.values())
        count = 'opened' if group == 'page' else 'seen'
        return {'status': 'incomplete' if group in self.incomplete or omitted else 'observed',
                'root_target_sha256': identity_digest(self.root),
                count: len(samples) + omitted,
                'closed': closed, 'active': len(samples) - closed,
                'omitted': omitted, 'samples': list(samples.values())}


class ReplayTransportLifecycle:
    """Observe acknowledged page and frame subscriptions for connection lifetimes."""

    def __init__(self):
        """Initialize the bounded transport lifecycle observation state.

        Returns:
            None.
        """
        self.enabled = set()
        self.records = {}
        self.omitted = 0
        self.unmatched = 0
        self.subscription_interrupted = False

    def observe(self, event, session, target, params, elapsed):
        """Record an eligible transport lifecycle notification in its original scope.

        Args:
            event: Observed protocol event type.
            session: Original session identity.
            target: Associated target identity.
            params: Observed event metadata.
            elapsed: Observation time in milliseconds.

        Returns:
            None; records bounded lifecycle or incomplete evidence.
        """
        kind, identifier, stage = event
        request = params.get(identifier) if isinstance(params, dict) else None
        if session not in self.enabled or not protocol_id(request) or not protocol_id(target):
            self.unmatched += 1
            return
        key = session, kind, request
        sample = self.records.get(key)
        if stage == 'start' and sample is None:
            if len(self.records) == MAX_TRANSPORT_SAMPLES:
                self.omitted += 1
                return
            self.records[key] = {
                'transport': kind, 'target_sha256': identity_digest(target),
                'request_sha256': identity_digest(request), 'started_ms': elapsed, 'closed_ms': None,
                'connection_evidence': None, 'error_observed': False, 'observer_detached': False,
            }
        elif sample is None or sample['closed_ms'] is not None and stage != 'close':
            self.unmatched += 1
        elif stage == 'close' and sample['closed_ms'] is None:
            sample['closed_ms'] = elapsed
        elif stage == 'error':
            sample['error_observed'] = True
        elif stage in ('frame', 'established'):
            sample['connection_evidence'] = stage
        elif stage == 'handshake' and sample['connection_evidence'] is None:
            sample['connection_evidence'] = 'handshake_response'

    def detached(self, sessions):
        """Retire observed transport state associated with detached sessions.

        Args:
            sessions: Detached session identities.

        Returns:
            None; updates retained lifecycle observations.
        """
        self.enabled.difference_update(sessions)
        for (session, _, _), sample in self.records.items():
            if session in sessions and sample['closed_ms'] is None:
                sample['observer_detached'] = True

    def report(self, required):
        """Summarize the bounded transport observations and whether coverage is required.

        Args:
            required: Whether the current scope expects observations.

        Returns:
            Observed, unavailable or incomplete status and retained scope evidence.
        """
        closed = sum(sample['closed_ms'] is not None for sample in self.records.values())
        lost = sum(sample['observer_detached'] for sample in self.records.values())
        incomplete = (self.omitted or self.unmatched or lost or self.subscription_interrupted
                      or bool(required - self.enabled))
        return {'status': 'incomplete' if incomplete else 'observed' if required else 'unavailable',
                'scope': 'managed_page_and_frame_sessions', 'monitored_sessions': len(self.enabled),
                'started': len(self.records) + self.omitted, 'closed': closed,
                'active': len(self.records) - closed - lost, 'lost': lost,
                'omitted': self.omitted, 'unmatched': self.unmatched,
                'subscription_interrupted': self.subscription_interrupted,
                'samples': list(self.records.values())}


class Broker:
    """Services Fetch on the continuously pumped browser pipe, including children."""
    def __init__(self, archive, send, emit, discovery=False, network_isolation=None,
                 observe_replay_policy=None):
        """Initialize the isolated recorded-response replay broker and its evidence owners.

        Args:
            archive: Validated recorded response archive.
            send: Callable for the owned browser transport.
            emit: Callable for owner-visible receipts.
            discovery: Existing discovery-only mode.
            network_isolation: Optional recorded isolation evidence.
            observe_replay_policy: Optional policy observation callback.

        Returns:
            None; initializes bounded session and evidence state.
        """
        if type(discovery) is not bool:
            raise ReplayError('invalid_discovery_mode')
        self.archive, self.send, self.emit = archive, send, emit
        self.started = time.monotonic()
        self.entry_request_accept, self.entry_document_requests = None, 0
        self.discovery = discovery
        self.network_isolation = network_isolation
        self.observe_replay_policy = observe_replay_policy
        self.discovery_session, self.discovery_frames = None, set()
        self.proposals, self.proposal_bytes, self.omitted_proposals, self.ineligible_requests = {}, 0, 0, 0
        self.asset_proposals, self.asset_request_origins, self.conflicting_proposals = {}, {}, set()
        self.asset_origin_absent_stylesheets = set()
        self.asset_origin_absent_assets = {}
        self.asset_request_variants = {}
        self.next_id, self.pending, self.attaching, self.sessions, self.targets = INTERNAL_ID, {}, {}, {}, {}
        self.session_targets, self.session_parents = {}, {}
        self.retired_sessions, self.retired_replies = set(), set()
        self.counts = {'served': 0, 'blocked': 0, 'cached_non_read_replies': 0, 'unreplayed_transports': 0, 'unmanaged_child_sessions':0}
        self.counts.update(discarded_replies=0, discarded_events=0, closed_aliases=0,
                           worker_startup_interruptions=0)
        self.interrupted_workers = []
        self.reasons, self.gaps = {}, {}
        self.refusal_samples, self.omitted_refusal_samples = {}, 0
        self.document_responses, self.omitted_document_responses = [], 0
        self.archive_read_responses, self.omitted_archive_read_responses = [], 0
        self.target_lifecycle = None
        self.transports = ReplayTransportLifecycle()
        self.outline_requested, self.outline = False, None

    def elapsed_ms(self):
        """Return elapsed replay time from the broker monotonic clock.

        Returns:
            Elapsed milliseconds.
        """
        elapsed=time.monotonic()-self.started
        if elapsed<0:raise ReplayError('replay_clock_changed')
        return int(elapsed*1000)

    def report(self):
        """Return the current bounded replay observation and lifecycle report.

        Returns:
            Recorded response counts, scope and lifecycle evidence with omissions.
        """
        isolation_recheck = self.observe_replay_policy() if self.observe_replay_policy is not None else None
        managed = {state['session'] for state in self.targets.values()
                   if self.sessions[state['session']] in ('page', 'iframe')} if not self.discovery else set()
        return {'schema': 1, 'mode': 'offline_response_replay', 'elapsed_ms':self.elapsed_ms(), **self.counts,
                'active_sessions':len(self.sessions), 'active_targets':len(self.targets),
                'retired_sessions':len(self.retired_sessions), 'retired_commands':len(self.retired_replies),
                'pending_detachments':sum(action[0]=='detach' for action in self.pending.values()),
                'blocked_reasons': dict(self.reasons), 'unsupported_targets': dict(self.gaps),
                'refused_request_samples': list(self.refusal_samples.values()),
                'omitted_refusal_samples': self.omitted_refusal_samples,
                'document_responses': self.document_responses.copy(),
                'omitted_document_responses': self.omitted_document_responses,
                'archive_read_responses': [receipt.copy() for receipt in self.archive_read_responses],
                'omitted_archive_read_responses': self.omitted_archive_read_responses,
                'related_pages': self.target_lifecycle.report('page') if self.target_lifecycle else {'status': 'unavailable'},
                'worker_targets': self.target_lifecycle.report('worker') if self.target_lifecycle else {'status': 'unavailable'},
                'transport_lifetimes': self.transports.report(managed),
                'interrupted_worker_samples': self.interrupted_workers.copy(),
                'network_isolation': self.network_isolation, 'isolation_recheck': isolation_recheck,
                'server_validation': 'not_performed', 'external_delivery': 'not_performed_by_replay'}

    def observe_refusal(self, request, resource_type, reason, session=None, frame=None):
        """Bounded context evidence, never raw URLs, headers, bodies or values.

        Samples count observed refusals. Existing blocked/served totals still
        count only acknowledged browser commands; these are not delivery proof.
        """
        try:
            url_sha256 = hashlib.sha256(request_url(request.get('url')).encode('utf-8')).hexdigest()
        except (ReplayError, UnicodeError):
            url_sha256 = None
        method = request.get('method')
        if method not in ('GET', 'HEAD', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS', 'CONNECT', 'TRACE'):
            method = 'Other'
        if resource_type not in ('Document', 'Stylesheet', 'Image', 'Media', 'Font', 'Script',
                                 'TextTrack', 'XHR', 'Fetch', 'Prefetch', 'EventSource', 'WebSocket',
                                 'Manifest', 'SignedExchange', 'Ping', 'CSPViolationReport', 'Preflight'):
            resource_type = 'Other'
        headers = request.get('headers', {})
        if not isinstance(headers, dict) or len(headers) > 128 or any(not isinstance(k, str) for k in headers):
            origin_state, preflight = 'malformed', None
        else:
            origins = [v for k, v in headers.items() if k.lower() == 'origin']
            origin_state = 'absent' if not origins else 'present' if len(origins) == 1 and isinstance(origins[0], str) else 'malformed'
            preflight = any(k.lower() in ('access-control-request-headers', 'access-control-request-method') for k in headers)
        target = self.session_targets.get(session)
        target_sha256 = identity_digest(target)
        primary = self.targets.get(target, {}).get('session')
        target_type = self.sessions.get(primary)
        frame_sha256 = identity_digest(frame)
        key = (url_sha256, method, resource_type, reason, origin_state, preflight,
               target_sha256, target_type, frame_sha256)
        observed_ms=self.elapsed_ms()
        if key in self.refusal_samples:
            self.refusal_samples[key]['observations'] += 1
            self.refusal_samples[key]['last_observed_ms'] = observed_ms
        elif len(self.refusal_samples) < 32:
            self.refusal_samples[key] = dict(url_sha256=url_sha256, method=method, resource_type=resource_type,
                                            reason=reason, origin_state=origin_state,
                                            preflight_headers_present=preflight, observations=1,
                                            browser_acknowledgments=0, interceptor_target_sha256=target_sha256,
                                            interceptor_target_type=target_type, request_frame_sha256=frame_sha256,
                                            first_observed_ms=observed_ms,last_observed_ms=observed_ms)
        else:
            self.omitted_refusal_samples += 1
            return None
        return key

    def call(self, method, params, session, action):
        """Register and send an owned internal protocol request for its existing pending action.

        Args:
            method: Existing protocol method.
            params: Protocol parameters.
            session: Optional owned session identity.
            action: Associated pending completion context.

        Returns:
            None; retains the exact pending request reference.

        Raises:
            ReplayError: Internal request or pending budget is invalid.
        """
        if len(self.pending) >= 128 or self.next_id >= 2**31-1:
            raise ReplayError('replay_command_budget_exceeded')
        self.next_id += 1
        self.pending[self.next_id] = action
        command = {'id': self.next_id, 'method': method, 'params': params}
        if session:
            command['sessionId'] = session
        self.send(command)

    def host(self, message):
        """Process one owner message against the current replay lifecycle.

        Args:
            message: Owner protocol message.

        Returns:
            True when the original message may be forwarded, False when handled locally.

        Raises:
            ReplayError: Invalid or unsupported owner message.
        """
        if (message['id'] >= INTERNAL_ID or message['method'].startswith('Fetch.')
                or message['method'] in ('Target.setAutoAttach', 'Target.autoAttachRelated',
                                         'Target.setDiscoverTargets', 'Target.setRemoteLocations')
                or not self.discovery and message['method'] == 'Network.setExtraHTTPHeaders'):
            raise ReplayError('replay_control_override')
        if isinstance(message.get('sessionId'), str) and message['sessionId'] in self.retired_sessions:
            self.emit(self.stale_reply(message))
            return False
        if message['method'] == 'Network.disable':
            session = message.get('sessionId')
            if isinstance(session, str) and session in self.transports.enabled:
                self.transports.enabled.remove(session)
                self.transports.subscription_interrupted = True
        if self.discovery:
            self.discovery_command(message)
            if message['method'] == 'Page.navigate':
                session = message.get('sessionId')
                if self.discovery_session is not None or self.sessions.get(session) != 'page':
                    raise ReplayError('discovery_navigation_scope_refused')
                self.discovery_session = session
        if message['method'] == 'SmartJobseeker.publicFormOutline':
            if not self.discovery:
                raise ReplayError('not_resource_discovery')
            session = message.get('sessionId')
            if not isinstance(session, str) or self.sessions.get(session) != 'page' or self.outline_requested:
                raise ReplayError('outline_session_or_budget_refused')
            self.outline_requested = True
            self.call('Accessibility.getFullAXTree', {}, session, ('outline', session, 'page', message['id'], False))
            return False
        if message['method'] == 'SmartJobseeker.discoveryReport':
            if not self.discovery:
                raise ReplayError('not_resource_discovery')
            new_assets=bool(self.asset_origin_absent_assets) or any(v.get('origin_absent_asset') for variants in self.asset_request_variants.values() for v in variants)
            self.emit({'id': message['id'], 'result': {**self.report(), 'schema':3 if new_assets else 2 if self.asset_request_variants else 1, 'mode':'resource_discovery',
                'urls':sorted(self.proposals),
                'child_documents':sorted(url for url, child in self.proposals.items() if child),
                'assets':{url:sorted(kinds) for url,kinds in sorted(self.asset_proposals.items())},
                'asset_request_origins':dict(sorted(self.asset_request_origins.items())),
                'asset_origin_absent_stylesheets':sorted(self.asset_origin_absent_stylesheets),
                'asset_origin_absent_assets':dict(sorted(self.asset_origin_absent_assets.items())),
                'asset_request_variants':dict(sorted(self.asset_request_variants.items())),
                'preload_projection_failures':self.archive.preload_projection_failures,
                'omitted_requests':self.omitted_proposals,
                'ineligible_requests':self.ineligible_requests, 'pending_commands':len(self.pending),
                'form_outline': self.outline, 'entry_request_accept':self.entry_request_accept,
                'entry_document_requests':self.entry_document_requests}})
            return False
        if message['method'] == 'SmartJobseeker.replayReport':
            if self.target_lifecycle is None:
                self.emit({'id': message['id'], 'result': self.report()})
            else:
                # A native round trip drains earlier browser notifications
                # before an observed lifecycle can be used for a decision.
                self.call('Target.getTargets', {'filter': REPLAY_TARGET_FILTER}, None,
                          ('target_report', None, None, message['id'], None))
            return False
        if message['method'] == 'Target.attachToTarget':
            if len(self.attaching) >= 16:
                raise ReplayError('replay_target_budget_exceeded')
            target=message.get('params',{}).get('targetId')
            if not isinstance(target,str) or not target or len(target)>512 or message['id'] in self.attaching:
                raise ReplayError('invalid_replay_target')
            self.attaching[message['id']] = (target, message.get('sessionId'))
        return True

    @staticmethod
    def stale_reply(message):
        """Build the explicit reply for a retired replay request.

        Args:
            message: Original owner message.

        Returns:
            Scoped stale-request reply.
        """
        reply = {'id':message['id'], 'error':{'code':-32000,'message':'Replay session detached; inspect the current page again'}}
        if message.get('sessionId'):
            reply['sessionId'] = message['sessionId']
        return reply

    def retire(self, session):
        """Invalidate this interceptor's aliases/descendants before releasing state.

        Old acknowledgements are consumed separately, never counted as service or
        used to resume a newly attached target. No request gains a live fallback.
        """
        removed = {session}
        while True:
            previous = len(removed)
            removed.update(s for s, parent in self.session_parents.items() if parent in removed)
            primary_targets = {self.session_targets[s] for s in removed
                               if self.targets.get(self.session_targets[s],{}).get('session') == s}
            removed.update(s for s, target in self.session_targets.items() if target in primary_targets)
            if len(removed) == previous:
                break
        commands = {key:action for key,action in self.pending.items() if action[1] in removed}
        if (len(self.retired_sessions) + len(removed) > MAX_RETIRED_SESSIONS
                or len(self.retired_replies) + len(commands) > MAX_RETIRED_REPLIES):
            raise ReplayError('replay_lifecycle_budget_exceeded')
        self.transports.detached(removed)
        self.retired_sessions.update(removed)
        self.retired_replies.update(commands)
        for key, action in commands.items():
            del self.pending[key]
            name, scoped, _, original, _ = action
            if name == 'outline':
                self.outline = {**public_form_outline(None),'reason':'browser_target_detached'}
                self.emit({'id':original,'sessionId':scoped,'result':self.outline})
            elif name in ('fetch','network_watch','auto','resume','discover_targets','target_census') and isinstance(original,dict) and 'id' in original:
                self.emit(self.stale_reply(original))
        for target, state in list(self.targets.items()):
            kept = []
            for reply in state['aliases']:
                if reply['result']['sessionId'] in removed:
                    self.emit(self.stale_reply(reply))
                else:
                    kept.append(reply)
            state['aliases'] = kept
            if state['session'] in removed:
                del self.targets[target]
        for scoped in removed:
            del self.sessions[scoped]
            del self.session_targets[scoped]
            del self.session_parents[scoped]
        # Losing an interceptor need not destroy its underlying target. Close
        # invalidated aliases/descendants too, so fresh attachment cannot leave
        # real browser sessions resident behind retired bookkeeping entries.
        for scoped in sorted(removed - {session}):
            self.call('Target.detachFromTarget', {'sessionId':scoped}, None,
                      ('detach', None, None, None, False))

    def discovery_command(self, message):
        """No candidate entry, arbitrary script, upload, click or live navigation."""
        method, params = message['method'], message.get('params')
        if not isinstance(params, dict):
            raise ReplayError('discovery_command_refused')
        if method in ('Page.enable', 'Network.enable', 'DOM.enable', 'CSS.enable', 'Browser.getVersion',
                      'SmartJobseeker.discoveryReport', 'SmartJobseeker.replayReport',
                      'SmartJobseeker.publicFormOutline') and not params:
            return
        if method == 'Target.createTarget' and params == {'url':'about:blank'}:
            return
        if method in ('Target.activateTarget','Target.attachToTarget'):
            keys = {'targetId'} | ({'flatten'} if method=='Target.attachToTarget' else set())
            target=params.get('targetId')
            if (set(params)==keys and isinstance(target,str) and 0<len(target)<=512
                    and not any(ord(c)<32 for c in target)
                    and (method!='Target.attachToTarget' or params['flatten'] is True)):
                return
        if method=='Page.navigate' and params=={'url':self.archive.entry_url}:
            return
        raise ReplayError('discovery_command_refused')

    def propose(self, request, reason, child_document, asset_kind=None, resource_type=None):
        """Retain an eligible bounded missing-response observation as discovery evidence.

        Args:
            request: Observed request metadata.
            reason: Recorded refusal reason.
            child_document: Child-document scope indicator.
            asset_kind: Optional observed resource class.
            resource_type: Optional protocol resource kind.

        Returns:
            None; retains only eligible observations, not a live request.
        """
        if reason not in ('response_not_recorded','origin_variant_not_recorded','request_variant_not_recorded','asset_variant_not_recorded') or request.get('method')!='GET':
            self.ineligible_requests += 1
            return
        # Only independently observed anonymous GET contexts can become variants.
        headers=request.get('headers',{})
        names=[key.lower() for key in headers if isinstance(key,str)] if isinstance(headers,dict) else []
        if (not isinstance(headers,dict) or len(headers)>128 or len(names)!=len(headers) or len(set(names))!=len(names)
                or any(not re.fullmatch(r"[!#$%&'*+.^_`|~0-9A-Za-z-]{1,256}",key)
                       or not isinstance(value,str) or len(value)>8192 or any(ord(c)<32 or ord(c)==127 for c in value)
                       for key,value in headers.items())
                or request.get('hasPostData') or 'postData' in request or 'postDataEntries' in request
                or any(key in names for key in ('cookie','authorization','proxy-authorization'))):
            self.ineligible_requests+=1
            return
        url=request_url(request['url'])
        if url in self.conflicting_proposals:
            self.ineligible_requests += 1
            return
        origins = [value for key, value in request.get('headers', {}).items() if key.lower() == 'origin']
        origin = None
        if origins:
            try:
                if len(origins) != 1 or asset_kind is None:
                    raise ReplayError('ambiguous_request_origin')
                origin = public_origin(origins[0])
                if origin not in self.archive.document_origins:
                    raise ReplayError('unadmitted_request_origin')
            except ReplayError:
                self.ineligible_requests += 1
                return
        absent_style = asset_kind == 'stylesheet' and origin_absent_stylesheet(request, resource_type)
        observed_kind=ASSET_TYPES.get(resource_type) or ('json' if resource_type=='Other' and url in self.archive.fetch_preloads else None)
        absent_asset=asset_kind if not absent_style and asset_kind is not None and observed_kind==asset_kind and anonymous_asset_get(request) else None
        effective_kind='stylesheet' if absent_style else absent_asset
        if reason!='response_not_recorded' and origin is None and effective_kind is None:
            self.ineligible_requests+=1
            return
        if url in self.proposals:
            variants=self.asset_request_variants.get(url)
            if variants is None:
                variants=[{'kinds':sorted(self.asset_proposals.get(url,set())),
                    'request_origin':self.asset_request_origins.get(url),
                    'origin_absent_stylesheet':url in self.asset_origin_absent_stylesheets}]
                if url in self.asset_origin_absent_assets:variants[0]['origin_absent_asset']=self.asset_origin_absent_assets[url]
            same=next((v for v in variants if v['request_origin']==origin and ('stylesheet' if v['origin_absent_stylesheet'] else v.get('origin_absent_asset'))==effective_kind),None)
            if same is not None:
                if asset_kind is not None and (effective_kind is None or same['kinds']==[asset_kind]):
                    same['kinds']=sorted(set(same['kinds'])|{asset_kind})
                    self.asset_proposals.setdefault(url,set()).add(asset_kind)
                self.proposals[url]|=child_document
                return
            # Proven absent-Origin assets of different types are also disjoint.
            # Unbound absence and mixed document/asset roles remain ambiguous.
            known=('origin',origin) if origin is not None else ('asset',effective_kind) if effective_kind is not None else None
            compatible=(asset_kind is not None and not child_document and not self.proposals[url] and known is not None
                and all((('origin',v['request_origin']) if v['request_origin'] is not None else ('asset','stylesheet' if v['origin_absent_stylesheet'] else v['origin_absent_asset']) if v.get('origin_absent_asset') or v['origin_absent_stylesheet'] else None) not in (None,known) for v in variants))
            if compatible:
                count=len(self.proposals)+sum(len(v)-1 for v in self.asset_request_variants.values())
                if len(variants)>=8 or count>=128:
                    self.omitted_proposals+=1
                    return
                proposed=[*variants,{'kinds':[asset_kind],'request_origin':origin,'origin_absent_stylesheet':absent_style}]
                if absent_asset is not None:proposed[-1]['origin_absent_asset']=absent_asset
                proposed.sort(key=lambda v:(v['request_origin'] or '',v['origin_absent_stylesheet'],v.get('origin_absent_asset','')))
                metadata={**self.asset_request_variants,url:proposed}
                remaining={key:value for key,value in self.asset_origin_absent_assets.items() if key!=url}
                if len(json.dumps([metadata,remaining]).encode('utf-8'))>128*1024:
                    self.omitted_proposals+=1
                    return
                self.asset_request_variants[url]=proposed
                self.asset_request_origins.pop(url,None)
                self.asset_origin_absent_stylesheets.discard(url)
                self.asset_origin_absent_assets.pop(url,None)
                self.asset_proposals.setdefault(url,set()).add(asset_kind)
                return
            self.ineligible_requests+=1
            self.conflicting_proposals.add(url)
            self.proposal_bytes-=len(url.encode('utf-8'))
            del self.proposals[url]
            self.asset_proposals.pop(url,None);self.asset_request_origins.pop(url,None)
            self.asset_origin_absent_stylesheets.discard(url);self.asset_request_variants.pop(url,None)
            self.asset_origin_absent_assets.pop(url,None)
            return
        if len(url)>4096 or len(self.proposals)+len(self.conflicting_proposals)+sum(len(v)-1 for v in self.asset_request_variants.values())>=128 or self.proposal_bytes+len(url.encode('utf-8'))>128*1024:
            self.omitted_proposals += 1
            return
        if absent_asset is not None and len(json.dumps([self.asset_request_variants,{**self.asset_origin_absent_assets,url:absent_asset}]).encode('utf-8'))>128*1024:
            self.omitted_proposals+=1
            return
        self.proposals[url]=child_document
        self.proposal_bytes+=len(url.encode('utf-8'))
        if asset_kind is not None:self.asset_proposals[url]={asset_kind}
        if origin is not None:self.asset_request_origins[url]=origin
        if absent_style:self.asset_origin_absent_stylesheets.add(url)
        if absent_asset is not None:self.asset_origin_absent_assets[url]=absent_asset

    def bind(self, session, kind, original, paused, target, parent=None):
        """Bind a new owned replay session to its observed target and existing lifecycle.

        Args:
            session: Session identity.
            kind: Target kind.
            original: Original pending owner reply or event.
            paused: Recorded target paused state.
            target: Observed target identity.
            parent: Optional owned parent session.

        Returns:
            None; records binding and pending lifecycle work.

        Raises:
            ReplayError: Session, parent or target binding is invalid.
        """
        if not isinstance(session, str) or not session or len(session) > 512 or any(ord(c)<32 for c in session) or session in self.sessions or session in self.retired_sessions:
            raise ReplayError('invalid_replay_session')
        if len(self.sessions) >= 64:
            raise ReplayError('replay_target_budget_exceeded')
        if not isinstance(target,str) or not target or len(target)>512:
            raise ReplayError('invalid_replay_target')
        if parent is not None and parent not in self.sessions:
            raise ReplayError('unknown_replay_parent')
        self.sessions[session] = kind
        self.session_targets[session], self.session_parents[session] = target, parent
        if target in self.targets:
            primary=self.targets[target]
            if paused:
                raise ReplayError('duplicate_auto_attached_target')
            if primary['ready']:
                self.emit(original)
            else:
                if len(primary['aliases'])>=16:
                    raise ReplayError('replay_target_budget_exceeded')
                primary['aliases'].append(original)
            return
        self.targets[target]={'session':session,'ready':False,'aliases':[]}
        action = ('fetch', session, kind, original, paused)
        if kind in ('page', 'iframe'):
            self.call('Fetch.enable', {'patterns': [{'urlPattern': '*', 'requestStage': 'Request'}]}, session, action)
        else:
            self.gaps[kind] = self.gaps.get(kind, 0) + 1
            self.after_fetch(session, kind, original, paused)

    def after_fetch(self, session, kind, original, paused):
        """Advance the existing target-binding lifecycle after the recorded fetch setup step.

        Args:
            session: Owned session identity.
            kind: Target kind.
            original: Original pending owner reply.
            paused: Recorded target paused state.

        Returns:
            None; registers the next owned lifecycle step.
        """
        self.call('Target.setAutoAttach', {'autoAttach': True, 'waitForDebuggerOnStart': True, 'flatten': True},
                  session, ('auto', session, kind, original, paused))

    def finish(self, session, original):
        """Finish the exact current target binding and release its retained owner replies.

        Args:
            session: Owned session identity.
            original: Original pending owner reply or event.

        Returns:
            None; establishes binding only after required lifecycle steps.

        Raises:
            ReplayError: Session is not bound.
        """
        for target_id, target in self.targets.items():
            if target['session']==session:
                if (not self.discovery and self.target_lifecycle is None and original is not None
                        and 'id' in original and self.session_parents[session] is None):
                    # Release the first host attach reply only after browser-wide
                    # discovery is installed and this page's context is known.
                    self.call('Target.setDiscoverTargets', {'discover': True}, None,
                              ('discover_targets', session, None, original, target_id))
                    return
                target['ready']=True
                if self.target_lifecycle is not None:
                    self.target_lifecycle.bound(target_id)
                if original is not None:
                    self.emit(original)
                for reply in target['aliases']:
                    self.emit(reply)
                target['aliases'].clear()
                return
        raise ReplayError('unbound_replay_session')

    def browser(self, message):
        """Process one browser message through the owned replay lifecycle and observation policy.

        Args:
            message: Observed browser protocol message.

        Returns:
            True when the original message may be relayed, False when handled internally or deliberately withheld.

        Raises:
            ReplayError: Invalid or inconsistent protocol/lifecycle evidence.
        """
        request_id = message.get('id')
        if request_id is not None and type(request_id) is not int:
            raise ReplayError('invalid_replay_message')
        if type(request_id) is int and request_id >= INTERNAL_ID:
            if request_id in self.retired_replies:
                self.retired_replies.remove(request_id)
                self.counts['discarded_replies'] += 1
                return False
            action = self.pending.pop(request_id, None)
            if action is None:
                raise ReplayError('unexpected_replay_reply')
            name, session, kind, original, extra = action
            if name == 'detach':
                error = message.get('error')
                if error is not None and not (isinstance(error,dict)
                        and error.get('code') in (-32000,-32602)
                        and error.get('message') == 'No session with given id'):
                    raise ReplayError('replay_alias_cleanup_failed')
                self.counts['closed_aliases'] += 1
                return False
            if name == 'outline':
                self.outline = public_form_outline(None if 'error' in message else message.get('result'))
                if 'error' in message:
                    self.outline['reason'] = 'browser_read_unavailable'
                self.emit({'id': original, 'sessionId': session, 'result': self.outline})
                return False
            if name in ('discover_targets', 'target_census', 'target_report'):
                result = message.get('result')
                if 'error' in message or message.get('sessionId') is not None or not isinstance(result, dict):
                    raise ReplayError('replay_target_discovery_failed')
                if name == 'discover_targets':
                    self.call('Target.getTargets', {'filter': REPLAY_TARGET_FILTER}, None,
                              ('target_census', session, None, original, extra))
                elif name == 'target_census':
                    self.target_lifecycle = ReplayTargetLifecycle(extra, result.get('targetInfos'), self.elapsed_ms())
                    self.finish(session, original)
                else:
                    self.target_lifecycle.reconcile(result.get('targetInfos'))
                    self.emit({'id': original, 'result': self.report()})
                return False
            if name == 'worker_exit_census':
                # The browser-level census survives loss of the child session.
                # A command error by itself does not establish worker exit.
                result = message.get('result')
                inventory = result.get('targetInfos') if isinstance(result, dict) else None
                if ('error' in message or message.get('sessionId') is not None
                        or not isinstance(inventory, list) or len(inventory) > 128
                        or any(not isinstance(info, dict) or info.get('type') != kind
                               or not protocol_id(info.get('targetId')) for info in inventory)):
                    raise ReplayError('replay_worker_exit_unverified')
                ids = {info['targetId'] for info in inventory}
                if len(ids) != len(inventory):
                    raise ReplayError('replay_worker_exit_unverified')
                if extra not in ids:
                    evidence = 'target_absent_from_census'
                    if original in self.sessions:
                        self.retire(original)
                elif original in self.retired_sessions:
                    evidence = 'native_session_detached'
                else:
                    raise ReplayError('replay_worker_exit_unverified')
                if len(self.interrupted_workers) < 32:
                    self.interrupted_workers.append({'target_type': kind, 'target_sha256': identity_digest(extra),
                                                     'evidence': evidence, 'observed_ms': self.elapsed_ms()})
                return False
            if 'error' in message:
                error = message['error']
                code = error.get('code') if isinstance(error, dict) else None
                if name == 'auto' and kind not in ('page', 'iframe'):
                    self.counts['unmanaged_child_sessions'] += 1
                elif (name == 'resume' and kind in WORKER_TARGET_TYPES and type(code) is int and code == -32000
                      and message.get('sessionId') in (None, session) and not self.discovery):
                    target = self.session_targets[session]
                    self.counts['worker_startup_interruptions'] += 1
                    self.call('Target.getTargets', {'filter': [{'type': kind}, {'exclude': True}]}, None,
                              ('worker_exit_census', None, kind, session, target))
                    return False
                else:
                    suffix = f'_{code}' if type(code) is int and abs(code) < 100_000 else ''
                    stage = f'{name}_{kind}' if kind in WORKER_TARGET_TYPES else name
                    raise ReplayError(f'replay_interception_failed_{stage}{suffix}')
            if name == 'reply':
                if message.get('sessionId') != session or not isinstance(message.get('result'), dict):
                    raise ReplayError('invalid_replay_response_acknowledgment')
                self.counts[kind] += 1
                if kind == 'blocked':
                    self.reasons[original] = self.reasons.get(original, 0) + 1
                    if extra is not None:
                        self.refusal_samples[extra]['browser_acknowledgments'] += 1
                elif original:
                    self.counts['cached_non_read_replies'] += 1
                if kind == 'served' and extra is not False:
                    if isinstance(extra, tuple) and extra[0] == 'archive_read':
                        self.archive_read_responses[extra[1]]['acknowledged'] = True
                    elif extra is None or len(self.document_responses) >= MAX_DOCUMENT_RESPONSES:
                        self.omitted_document_responses += 1
                    else:
                        self.document_responses.append(extra)
            elif name == 'fetch':
                if self.discovery:
                    self.after_fetch(session, kind, original, extra)
                else:
                    self.call('Network.enable',
                              {'maxTotalBufferSize': 0, 'maxResourceBufferSize': 0, 'maxPostDataSize': 0},
                              session, ('network_watch', session, kind, original, extra))
            elif name == 'network_watch':
                if message.get('sessionId') != session or not isinstance(message.get('result'), dict):
                    raise ReplayError('invalid_replay_network_observer_acknowledgment')
                self.transports.enabled.add(session)
                self.after_fetch(session, kind, original, extra)
            elif name == 'auto':
                if extra:
                    self.call('Runtime.runIfWaitingForDebugger', {}, session, ('resume', session, kind, original, extra))
                else:
                    self.finish(session,original)
            elif name == 'resume':
                self.finish(session,original)
            return False
        if request_id in self.attaching:
            target, parent=self.attaching.pop(request_id)
            if parent in self.retired_sessions:
                self.emit(self.stale_reply(message))
                return False
            if 'error' not in message:
                self.bind(message.get('result', {}).get('sessionId'), 'page', message, False,target,parent)
                return False
        method = message.get('method')
        if method in ('Target.targetCreated', 'Target.targetDestroyed', 'Target.targetInfoChanged'):
            # The private census consumes browser events, including raw URLs
            # and titles. Only the bounded identity report leaves this broker.
            if self.target_lifecycle is not None and message.get('sessionId') is None:
                params = message.get('params')
                if not isinstance(params, dict):
                    self.target_lifecycle.incomplete.update(self.target_lifecycle.observations)
                elif method == 'Target.targetCreated':
                    self.target_lifecycle.opened(params.get('targetInfo'), self.elapsed_ms(), self.targets)
                elif method == 'Target.targetDestroyed':
                    self.target_lifecycle.closed(params.get('targetId'), self.elapsed_ms())
            return False
        if method == 'Target.detachedFromTarget':
            params = message.get('params',{})
            detached = params.get('sessionId') if isinstance(params,dict) else None
            if not isinstance(detached,str) or not detached or len(detached)>512 or any(ord(c)<32 for c in detached):
                raise ReplayError('invalid_replay_detachment')
            if detached in self.sessions:
                self.retire(detached)
                return True
            if detached in self.retired_sessions:
                self.counts['discarded_events'] += 1
                return False
        scoped = message.get('sessionId')
        if isinstance(scoped,str) and scoped in self.retired_sessions:
            if request_id is not None:
                self.emit(self.stale_reply(message))
            else:
                self.counts['discarded_events'] += 1
            return False
        if self.discovery and isinstance(method, str) and method.startswith('Accessibility.'):
            return False  # Raw accessibility events may contain control values.
        params = message.get('params', {})
        if self.discovery and scoped is not None and scoped == self.discovery_session:
            frame = params.get('frameId')
            if isinstance(frame, str) and 0 < len(frame) <= 512:
                if method == 'Page.frameAttached' and len(self.discovery_frames) < 256:
                    self.discovery_frames.add(frame)
                elif method == 'Page.frameDetached':
                    self.discovery_frames.discard(frame)
        if method == 'Target.attachedToTarget' and params.get('waitingForDebugger') is True:
            kind = params.get('targetInfo', {}).get('type')
            if kind not in ('page', 'iframe', *WORKER_TARGET_TYPES):
                raise ReplayError('unsupported_replay_target')
            self.bind(params.get('sessionId'), kind, message, True,params.get('targetInfo',{}).get('targetId'),message.get('sessionId'))
            return False
        transport = TRANSPORT_EVENTS.get(method) if isinstance(method, str) else None
        if transport is not None:
            if transport[2] == 'start':
                self.counts['unreplayed_transports'] += 1
            if not self.discovery:
                target = self.session_targets.get(scoped) if isinstance(scoped, str) else None
                primary = self.targets.get(target, {}).get('session')
                self.transports.observe(transport, primary, target, params, self.elapsed_ms())
                if method == 'Network.webSocketFrameSent':
                    # Preserve the driver's non-read counter without retaining
                    # the frame, headers, endpoint, or request identifier.
                    self.emit({'method': method})
                return False
        if method == 'Fetch.requestPaused':
            session, paused_id = message.get('sessionId'), params.get('requestId')
            if session not in self.sessions or not isinstance(paused_id, str) or not paused_id or len(paused_id) > 512 or any(ord(c) < 32 for c in paused_id):
                raise ReplayError('invalid_replay_pause')
            request = params.get('request', {})
            if not isinstance(request, dict):
                raise ReplayError('invalid_replay_pause')
            if (self.discovery and params.get('resourceType') == 'Document'
                    and request.get('method') == 'GET' and request.get('url') == self.archive.entry_url):
                self.entry_document_requests = min(128, self.entry_document_requests + 1)
                headers = request.get('headers', {})
                values = [value for key, value in headers.items() if isinstance(key, str) and key.lower() == 'accept'] if isinstance(headers, dict) else []
                if (self.entry_document_requests == 1 and len(values) == 1 and public_document_accept(values[0])
                        and not request.get('hasPostData') and 'postData' not in request and 'postDataEntries' not in request
                        and not any(str(key).lower() in ('origin','cookie','authorization','proxy-authorization',
                            'content-length','transfer-encoding','content-type','access-control-request-method',
                            'access-control-request-headers') for key in headers)):
                    self.entry_request_accept = values[0]
                else:
                    self.entry_request_accept = None
            result, reason = self.archive.response(request, params.get('resourceType'))
            if result is None:
                sample = self.observe_refusal(request, params.get('resourceType'), reason, session, params.get('frameId'))
                if self.discovery:
                    frame = params.get('frameId')
                    child_document = self.discovery_session is not None and params.get('resourceType') == 'Document' and (
                        session == self.discovery_session
                        and isinstance(frame, str) and frame in self.discovery_frames
                        or self.sessions[session] == 'iframe'
                        and self.session_parents.get(session) == self.discovery_session)
                    owned_scope = self.discovery_session is not None and (session == self.discovery_session
                        or self.sessions[session] == 'iframe' and self.session_parents.get(session) == self.discovery_session)
                    asset_kind = ASSET_TYPES.get(params.get('resourceType')) if owned_scope else None
                    if owned_scope and params.get('resourceType') == 'Other' and request.get('url') in self.archive.fetch_preloads:
                        asset_kind = 'json'
                    self.propose(request, reason, child_document, asset_kind, params.get('resourceType'))
                if not self.discovery:
                    # Tell the entry loop immediately, without disclosing any
                    # request details. The report still counts only browser ACKs.
                    self.emit({'method': 'SmartJobseeker.replayRequestRefused'})
                self.call('Fetch.failRequest', {'requestId': paused_id, 'errorReason': 'BlockedByClient'}, session, ('reply', session, 'blocked', reason, sample))
            else:
                body_sha256 = result.pop('archive_body_sha256')
                receipt = (document_response_receipt(session, params, request, result['responseCode'], body_sha256)
                           if not self.discovery and params.get('resourceType') == 'Document' else False)
                if (not self.discovery and params.get('resourceType') in ('Fetch', 'XHR')
                        and self.sessions[session] in ('page', 'iframe') and request.get('method') == 'GET'):
                    read = document_response_receipt(session, params, request, result['responseCode'], body_sha256)
                    if read is None or not read['bodyless_get'] or len(self.archive_read_responses) >= MAX_ARCHIVE_READ_RESPONSES:
                        self.omitted_archive_read_responses += 1
                    else:
                        receipt = ('archive_read', len(self.archive_read_responses))
                        self.archive_read_responses.append(dict(read, acknowledged=False))
                self.call('Fetch.fulfillRequest', {'requestId': paused_id, **result}, session,
                          ('reply', session, 'served', request.get('method') not in ('GET', 'HEAD'), receipt))
            return False
        return True
