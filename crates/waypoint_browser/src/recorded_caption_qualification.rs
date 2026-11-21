use super::*;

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
td { padding: 6px }
</style>
<form>
 <div class=row><span>Place of residence</span>
  <select id=paired name=a7 required><option value="">Choose</option><option>Canada</option></select>
 </div>
 <div class="row below"><span>Office language</span>
  <select id=stacked name=b7><option>Choose</option><option>French</option></select>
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
</form>"#;
    let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}", html.len());
    let response =
        waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
            .unwrap();
    let mut builder =
        crate::rehearsal_capture::SnapshotBuilder::start(&folder.join("select-captions"), url)
            .unwrap();
    builder.add(url, response).unwrap();
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    let inspected = driver.open(url);
    let detail = driver.screenshot_field_detail_with_labels("#wide", false);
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
        ]
    );
    assert!(form.schema.fields[0].required);
    let (image, bounds) = detail.unwrap();
    let bounds = bounds.unwrap();
    assert!(!image.is_empty());
    assert_eq!(
        bounds.adjacent_caption.as_deref(),
        Some("Local service area")
    );
    assert!(bounds.bounds[2] - bounds.bounds[0] > 720.0);
}
