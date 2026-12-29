use crate::model::DiskSnapshot;

pub fn render_json(snap: &DiskSnapshot, pretty: bool) -> Result<String, serde_json::Error> {
    if pretty {
        serde_json::to_string_pretty(snap)
    } else {
        serde_json::to_string(snap)
    }
}
