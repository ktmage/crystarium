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
extern "js" fn fail(message : String) -> Unit =
  #| (message) => globalThis.crystariumPoc.fail(message)

///|
async fn main {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium_api.Runtime::new(driver)
    let key : @crystarium_api.ServiceKey[(String) -> String] = @crystarium_api.ServiceKey::new(
      "read-text",
    )
    let reader : @crystarium_api.Plugin[String] = @crystarium_api.Plugin::new(
      (ctx, language) => {
        start_plugin(language)
        ignore(ctx.effect(_ => stop_plugin(language)))
        ctx.provide(key, path => read_plugin(language, path))
      },
      provides=[key.id()],
    )
    let consumer : @crystarium_api.Plugin[Unit] = @crystarium_api.Plugin::new(
      (ctx, _) => {
        ctx.service(key).call(read => observe_text(read("/workspace/note.txt")))
      },
      requires=[{ key: key.id(), required: true, }],
    )
    let (_, consumer_operation) = runtime.root().install(consumer, ())
    require_success(consumer_operation.wait())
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
fn require_success(result : @crystarium_api.OperationResult) -> Unit {
  guard result is @crystarium_api.OperationResult::Succeeded(_) else {
    fail("plugin lifecycle failed")
    abort("plugin lifecycle failed")
  }
}
