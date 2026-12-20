import wit_world
from componentize_py_types import Err
from wit_world.imports import host


class WitWorld(wit_world.WitWorld):
    def start(self) -> None:
        host.record_event("python:start")

    def read_text(self, path: str) -> str:
        try:
            with open(path, encoding="utf-8") as source:
                return source.read()
        except OSError as error:
            raise Err(str(error)) from error

    def stop(self) -> None:
        host.record_event("python:stop")
