wit_bindgen::generate!({
    path: "../../contract/plugin.wit",
    world: "workspace-provider",
});

struct Workspace;

impl exports::crystarium::sdk::workspace::Guest for Workspace {
    fn read_text(path: String) -> Result<String, String> {
        if path != "/workspace/note.txt" {
            return Err(format!("path is not readable: {path}"));
        }
        std::fs::read_to_string(path).map_err(|error| error.to_string())
    }
}

export!(Workspace);
