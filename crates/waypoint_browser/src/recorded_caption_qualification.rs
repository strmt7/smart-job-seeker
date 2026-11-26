use super::*;

fn recorded_html(html: &str) -> waypoint_net::CapturedResponse {
    let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}", html.len());
    waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024).unwrap()
}

#[test]
#[ignore = "explicit contained engine; verifies adjacent native select captions"]
fn recorded_select_uses_one_visible_caption_without_overriding_explicit_labels() {
    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let url = "https://fixture.invalid/select-captions";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
<style>
body { font: 18px system-ui; margin: 24px; max-width: 960px }
.row { display: flex; align-items: center; gap: 16px; margin-bottom: 10px }
.below { align-items: flex-start; flex-direction: column; gap: 4px }
.wide select { flex: 1 }
.clipped { width: 28px; border-right: 170px solid transparent; overflow: hidden; white-space: nowrap }
.transformed { transform: translateX(32px) scale(.9); transform-origin: left center }
td { padding: 6px }
</style>
<form>
 <div class=row><span>Place of residence</span>
  <select id=paired name=a7 required><option value="">Choose</option><option>Canada</option></select>
 </div>
 <div class="row below"><span>Office language</span>
  <select id=stacked name=b7><option value="" disabled selected>Choose after a separate request</option><option>French</option></select>
 </div>
 <div class=row><span>Which city?</span><span>Current worksite</span>
  <select id=ambiguous name=c7><option>Choose</option><option>Halifax</option></select>
 </div>
 <div class=row><label for=declared>Interview location</label><span>Candidate address</span>
  <select id=declared name=d7><option>Choose</option><option>Halifax</option></select>
 </div>
 <table><tr><td>Home province</td><td>
  <select id=cell name=e7><option>Choose</option><option>Nova Scotia</option></select>
 </td></tr></table>
 <div class=row><span style="position:absolute;left:1100px">Past employer address</span>
  <select id=distant name=f7><option>Choose</option><option>Halifax</option></select>
 </div>
 <div class="row wide"><span>Local service area</span>
  <select id=wide name=g7><option>Choose</option><option>Central</option></select>
 </div>
 <div class="row transformed"><span><strong>Service</strong> territory</span>
  <select id=transformed name=h7><option>Choose</option><option>Western</option></select>
 </div>
 <div class=row><span class=clipped>Internal mailing area</span>
  <select id=clipped name=i7><option>Choose</option><option>Northern</option></select>
 </div>
 <div style="clip-path: inset(0 0 0 98px)">
  <div class=row><span style="min-width:160px">Former service area *</span>
   <select id=masked name=j7><option>Choose</option><option>Pacific</option></select>
  </div>
 </div>
</form>"#;
    let mut builder =
        crate::rehearsal_capture::SnapshotBuilder::start(&folder.join("select-captions"), url)
            .unwrap();
    builder.add(url, recorded_html(html)).unwrap();
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    let inspected = driver.open(url);
    let node = driver.node_id("#wide").unwrap().unwrap();
    let quad = driver.node_capture_bounds(node).unwrap();
    let context = driver.screenshot_field_context("#wide");
    let control = driver.screenshot_control("#wide");
    let detail = driver.screenshot_field_detail_with_labels("#wide", false);
    let transformed = driver.screenshot_field_detail_with_labels("#transformed", false);
    let clipped = driver.screenshot_field_detail_with_labels("#clipped", false);
    assert!(driver.execute(&BrowserCommand::Close).is_ok());
    assert!(ready.appcontainer && ready.capabilities == 0);
    let form = inspected.unwrap();
    let labels: Vec<_> = form
        .schema
        .fields
        .iter()
        .map(|field| (field.selector.as_str(), field.label.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            ("#paired", "Place of residence"),
            ("#stacked", "Office language"),
            ("#ambiguous", "c7"),
            ("#declared", "Interview location"),
            ("#cell", "Home province"),
            ("#distant", "f7"),
            ("#wide", "Local service area"),
            ("#transformed", "Service territory"),
            ("#clipped", "i7"),
            ("#masked", "j7"),
        ]
    );
    assert!(form.schema.fields[0].required);
    assert!(!form.schema.fields[9].required);
    use waypoint_applications::form_mapping::FormFieldType;
    for (index, prompt, available) in [
        (0, "Choose", "Canada"),
        (1, "Choose after a separate request", "French"),
    ] {
        let field = &form.schema.fields[index];
        assert_eq!(field.context.select_prompt.as_deref(), Some(prompt));
        assert_eq!(
            field.field_type,
            FormFieldType::Select {
                options: vec![available.into()]
            }
        );
    }
    assert!(form.schema.fields[7].context.select_prompt.is_none());
    assert!(quad[2] - quad[0] > STANDARD_FIELD_CAPTURE_WIDTH);
    for (name, image) in [("wide-context", context), ("wide-control", control)] {
        std::fs::write(folder.join(format!("{name}.base64")), image.unwrap()).unwrap();
    }
    let (image, bounds) = detail.unwrap();
    let bounds = bounds.unwrap();
    assert!(!image.is_empty());
    assert_eq!(
        bounds.adjacent_caption.as_deref(),
        Some("Local service area")
    );
    assert!(bounds.bounds[2] - bounds.bounds[0] > 720.0);
    let (image, bounds) = transformed.unwrap();
    assert_eq!(
        bounds.unwrap().adjacent_caption.as_deref(),
        Some("Service territory")
    );
    assert!(clipped.unwrap().1.is_none());
    std::fs::write(folder.join("transformed-caption.base64"), image).unwrap();
}

#[test]
#[ignore = "explicit contained engine; verifies caption and image identity in an archived child frame"]
fn recorded_embedded_select_uses_only_unclipped_captions() {
    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let entry = "https://fixture.invalid/dispatch";
    let embedded = "https://dispatch-fields.invalid/fields";
    let outer = format!(
        r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
<h1>Route assignment</h1>
<label>Office zone<select id=zone><option>Choose</option><option>Central</option></select></label>
<iframe title="Dispatch details" src="{embedded}" width=540 height=220 style="display:block;margin:18px;border:4px solid #999"></iframe>"#
    );
    let inner = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
<style>
body { font: 18px system-ui; margin: 14px }
.row {display:flex; align-items:center; gap:14px; margin-bottom:8px; padding:5px; overflow:hidden}
.clipped {width:24px; border-right:175px solid transparent; white-space:nowrap; overflow:clip}
</style>
<form>
 <div class="row"><span>Delivery district</span>
  <select id=zone name=q2 required><option value="">Choose</option><option>North Wharf</option></select>
 </div>
 <div class="row"><span class=clipped>Former sorting center</span>
  <select id=center name=q3><option>Choose</option><option>Meadow</option></select>
 </div>
</form>"#;
    let mut builder =
        crate::rehearsal_capture::SnapshotBuilder::start(&folder.join("embedded-captions"), entry)
            .unwrap();
    builder.add(entry, recorded_html(&outer)).unwrap();
    builder.add(embedded, recorded_html(inner)).unwrap();
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0);
    let outer = driver.open(entry).unwrap();
    assert_eq!(outer.schema.fields[0].label, "Office zone");
    let frames = driver.captured_frames().unwrap();
    assert_eq!(
        frames.frames.len(),
        1,
        "uninspected frames: {}",
        frames.uninspected
    );
    assert_eq!(frames.frames[0].origin(), "https://dispatch-fields.invalid");
    let child = driver.enter_captured_frame(&frames.frames[0]).unwrap();
    assert_eq!(child.schema.fields.len(), 2);
    let district = &child.schema.fields[0];
    let (image, bounds) = driver
        .screenshot_field_detail_with_labels(&district.selector, false)
        .unwrap();
    let clipped =
        driver.screenshot_field_detail_with_labels(&child.schema.fields[1].selector, false);
    let replay = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    assert_ne!(district.selector, outer.schema.fields[0].selector);
    assert_eq!(district.label, "Delivery district");
    assert!(district.required);
    assert_eq!(child.schema.fields[1].label, "q3");
    assert_eq!(
        bounds.unwrap().adjacent_caption.as_deref(),
        Some("Delivery district")
    );
    assert_eq!(
        clipped.err().map(|error| error.to_string()).as_deref(),
        Some("No unambiguous embedded label crop is available")
    );
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    assert_eq!(replay["blocked"], 0);
    std::fs::write(folder.join("embedded-caption.base64"), image).unwrap();
}
