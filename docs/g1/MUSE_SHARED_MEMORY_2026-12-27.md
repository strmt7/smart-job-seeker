# Memory safeguards for shared Muse sessions on Windows, 27 December 2026

## Private fallback reservation

After preflight, [the installed client](../../apps/web_app/src/installed_strata.py)
reserves a private session before hashing the model assets. Only the creator
of the [named Windows mutex](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-createmutexw)
proceeds. The client holds a non-inherited handle through teardown. A competing
worker reports busy immediately. Shared clients keep using Strata admission.

Windows CPython 3.13 passed the reservation ordering and lifetime tests.
With an isolated name in the [global namespace](https://learn.microsoft.com/en-us/windows/win32/termserv/kernel-object-namespaces),
a separate process saw busy while the first worker held the handle.
After a simulated exception, a new process acquired the reservation.
The registered Control interpreter on CPython 3.12.15 also acquired a single
reservation. Cross-account contention and abrupt process termination remain
untested. Unrelated launchers can operate outside this reservation.

## Shared HTTP reads under memory pressure

The [memory monitor](../../apps/web_app/src/strata_runtime.py) samples every
500 ms. On pressure the guard records the failure, shuts down the current
client socket and rejects later calls in that workflow. Direct `recv_into`
calls use at most 200 ms per wait, preserving the original timeout per raw
read. This avoids relying on [Winsock readiness](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-select)
remaining valid or resuming a [timed-out buffered socket](https://docs.python.org/3.13/library/socket.html#socket.socket.makefile).

A private probe ran each interpreter with `-I -B` and real loopback socket
pairs. It simulated 7 GiB of available system commit while the client waited
for headers or a partial body after the HTTP connection handed the socket
to the response.
Times measure the interval from the pressure callback to exit from `post`.

| Interpreter | Waiting for headers | Waiting for body |
|---|---:|---:|
| CPython 3.13.17 | 108 ms | 94 ms |
| Registered Control CPython 3.12.15 | 110 ms | 110 ms |

The callback fired 500–515 ms after the first blocked read. All four cases
reported the same commit limit in the client and monitor. Both sockets closed,
the guard cleared and no monitor threads or probe processes remained.

These single observations cover client reads. They establish no latency
guarantee for connection or upload, server-side cancellation, GPU memory
recovery or completed applications. The probe used no live engine or model.

## Reproduce the checked-in regressions

Run from the checkout root on Windows. The [tests](../../tools/tests/test_qualify_search_model.py)
exercise private reservation, pressure, delayed completion, stale readiness
and ordinary timeout. The timing table came from the separate monitor probe.

```powershell
py -3.13 -B -m unittest discover -s tools/tests -p test_qualify_search_model.py -k test_private_session -k test_only_private_fallback
py -3.13 -B -m unittest discover -s tools/tests -p test_qualify_search_model.py -k test_shared_socket_reads -k test_shared_commit_pressure -k test_shared_pressure
```
