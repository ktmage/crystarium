wit_bindgen::generate!({
    path: "../../../../contract/plugin.wit",
    world: "plugin-rust",
});

struct Plugin;

impl exports::crystarium::sdk::rust_api::Guest for Plugin {
    fn start() {}

    fn read_text(path: String) -> Result<String, String> {
        crystarium::sdk::workspace::read_text(&path)
    }

    fn stop() {}
}

export!(Plugin);
