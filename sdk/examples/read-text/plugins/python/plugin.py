from componentize_py_types import Err
from wit_world import exports
from wit_world.imports import workspace


class PythonApi(exports.PythonApi):
    def start(self) -> None:
        pass

    def read_text(self, path: str) -> str:
        try:
            return workspace.read_text(path)
        except Err:
            raise
        except Exception as error:
            raise Err(str(error)) from error

    def stop(self) -> None:
        pass
