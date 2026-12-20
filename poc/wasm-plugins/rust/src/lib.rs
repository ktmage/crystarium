wit_bindgen::generate!({ path: "../wit", world: "plugin" });

struct Plugin;

impl Guest for Plugin {
    fn start() {
        crystarium::poc::host::record_event("rust:start");
    }

    fn read_text(path: String) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|error| error.to_string())
    }

    fn stop() {
        crystarium::poc::host::record_event("rust:stop");
    }
}

export!(Plugin);
