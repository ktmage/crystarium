///|
async test "removing a fallback provider preserves a pending consumer stop" {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let child = runtime.root().shadow()
    let shared : @service.ServiceKey[Int32] = @service.ServiceKey::new("shared")
    let downstream : @service.ServiceKey[Int32] = @service.ServiceKey::new(
      "downstream",
    )
    let entered = @manual_driver.Gate::new()
    let release = @manual_driver.Gate::new()
    let leaf_finished = @manual_driver.Gate::new()
    let middle_cleanups = Ref(0)
    let provider : @crystarium.Plugin[Int32] = @crystarium.Plugin::new(
      (ctx, value) => ctx.provide(shared, value),
      provides=[shared.id()],
    )
    let replacement : @crystarium.Plugin[Unit] = @crystarium.Plugin::new((_, _) => {
      ()
    })
    let middle : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => {
        ctx.provide(downstream, 3)
        ignore(ctx.effect(_ => middle_cleanups.val += 1))
      },
      provides=[downstream.id()],
      requires=[{ key: shared.id(), required: true, }],
    )
    let leaf : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => {
        ignore(
          ctx.effect(_ => {
            entered.open()
            release.wait()
            leaf_finished.open()
          }),
        )
      },
      requires=[{ key: downstream.id(), required: true, }],
    )
    let (fallback, fallback_install) = runtime.root().install(provider, 1)
    ignore(fallback_install.wait(timeout_ms=1000))
    let (near, near_install) = child.install(provider, 2)
    ignore(near_install.wait(timeout_ms=1000))
    let (middle_handle, middle_install) = child.install(middle, ())
    ignore(middle_install.wait(timeout_ms=1000))
    ignore(child.install(leaf, ()).1.wait(timeout_ms=1000))
    assert_eq(
      middle_handle.snapshot().dependencies[0].provider,
      Some(near.id()),
    )
    let replacing = near.replace(replacement, ())
    entered.wait()
    let removing = fallback.remove()
    release.open()
    leaf_finished.wait()
    let removed = Some(removing.wait(timeout_ms=200)) catch {
      @crystarium.CrystariumError::WaitTimeout => None
      error => raise error
    }
    let observed = (
      removed is Some(@crystarium.OperationResult::Succeeded(_)),
      replacing.result() is Some(@crystarium.OperationResult::Cancelled(_, _)),
      near.snapshot().state,
      middle_handle.snapshot().state,
      middle_cleanups.val,
    )
    let independent : @crystarium.Plugin[Unit] = @crystarium.Plugin::new((_, _) => {
      ()
    })
    let (unrelated, unrelated_install) = runtime
      .root()
      .shadow()
      .install(independent, ())
    let unrelated_result = unrelated_install.wait(timeout_ms=1000)
    let unrelated_state = unrelated.snapshot().state
    ignore(runtime.close().wait(timeout_ms=1000))
    assert_true(unrelated_result is @crystarium.OperationResult::Succeeded(_))
    assert_eq(unrelated_state, @crystarium.State::Active)
    assert_eq(
      observed,
      (true, true, @crystarium.State::Active, @crystarium.State::Waiting, 1),
    )
  })
}
