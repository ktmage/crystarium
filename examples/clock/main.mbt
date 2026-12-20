///|
async fn wait_for_change(operation : @crystarium.Operation) -> Unit {
  match operation.wait() {
    @crystarium.OperationResult::Succeeded(_) => ()
    @crystarium.OperationResult::Failed(_, _) => abort("change failed")
    @crystarium.OperationResult::Cancelled(_, _) => abort("change cancelled")
  }
}

///|
async fn main {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let clock : @crystarium.ServiceKey[String] = @crystarium.ServiceKey::new(
      "clock",
    )
    let display : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => println(ctx.service(clock).call(time => time)),
      requires=[{ key: clock.id(), required: true, }],
    )
    let fixed_clock : @crystarium.Plugin[String] = @crystarium.Plugin::new(
      (ctx, time) => ctx.provide(clock, time),
      provides=[clock.id()],
    )
    let (_, waiting) = runtime.root().install(display, ())
    wait_for_change(waiting)
    let (handle, installed) = runtime.root().install(fixed_clock, "12:00")
    wait_for_change(installed)
    wait_for_change(handle.update(fixed_clock, "13:00"))
    wait_for_change(runtime.close())
  })
}
