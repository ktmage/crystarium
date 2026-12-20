///|
extern "js" fn start_plugin(language : String) -> Unit =
  #| (language) => globalThis.crystariumPoc.start(language)

///|
extern "js" fn read_plugin(language : String, path : String) -> String =
  #| (language, path) => globalThis.crystariumPoc.read(language, path)

///|
extern "js" fn stop_plugin(language : String) -> Unit =
  #| (language) => globalThis.crystariumPoc.stop(language)

///|
extern "js" fn observe_text(text : String) -> Unit =
  #| (text) => globalThis.crystariumPoc.observe(text)

///|
extern "js" fn finish() -> Unit =
  #| () => globalThis.crystariumPoc.finish()

///|
async fn main {
  @async_driver.with_driver(driver => {
    let runtime = @runtime.Runtime::new(driver)
    let key : @service.ServiceKey[(String) -> String] = @service.ServiceKey::new(
      "read-text",
    )
    let reader : @runtime.Plugin[String] = @runtime.Plugin::new(
      (ctx, language) => {
        start_plugin(language)
        ignore(ctx.effect(_ => stop_plugin(language)))
        ctx.provide(key, path => read_plugin(language, path))
      },
      provides=[key.id()],
    )
    let consumer : @runtime.Plugin[Unit] = @runtime.Plugin::new(
      (ctx, _) => {
        ctx.service(key).call(read => observe_text(read("/workspace/note.txt")))
      },
      requires=[{ key: key.id(), required: true, }],
    )
    ignore(runtime.root().install(consumer, ()).1.wait())
    let (handle, operation) = runtime.root().install(reader, "rust")
    require_success(operation.wait())
    for language in ["typescript", "python"] {
      require_success(handle.update(reader, language).wait())
    }
    require_success(runtime.close().wait())
  })
  finish()
}

///|
fn require_success(result : @runtime.OperationResult) -> Unit {
  guard result is @runtime.Succeeded(_) else {
    abort("plugin lifecycle failed")
  }
}
