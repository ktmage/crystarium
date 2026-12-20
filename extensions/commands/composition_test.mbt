///|
async test "service registrations belong to callers and independent installation orders agree" {
  for reverse in [false, true] {
    @async_driver.with_driver(driver => {
      let runtime = @crystarium.Runtime::new(driver)
      let key : @crystarium.ServiceKey[@commands.Commands] = @crystarium.ServiceKey::new(
        "commands",
      )
      let registry = @commands.CommandRegistry::new()
      let provider = registry.plugin(key)
      ignore(runtime.root().install(provider, ()).1.wait())
      let writer : @crystarium.Plugin[String] = @crystarium.Plugin::new(
        (ctx, name) => {
          ignore(
            ctx
            .service(key)
            .call(commands => commands.register(name, input => input + "!")),
          )
        },
        requires=[{ key: key.id(), required: true, }],
      )
      let reader : Ref[@crystarium.Context?] = Ref(None)
      let inspector : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
        (ctx, _) => reader.val = Some(ctx),
        requires=[{ key: key.id(), required: true, }],
      )
      ignore(runtime.root().install(inspector, ()).1.wait())
      let names = if reverse { ["echo", "help"] } else { ["help", "echo"] }
      let handles : Map[String, @crystarium.Handle] = Map([])
      for name in names {
        let (handle, installed) = runtime.root().child().install(writer, name)
        ignore(installed.wait())
        handles[name] = handle
      }
      let service = reader.val.unwrap().service(key)
      assert_eq(service.call(commands => commands.names()), ["echo", "help"])
      ignore(handles["help"].remove().wait())
      assert_eq(service.call(commands => commands.names()), ["echo"])
      assert_eq(service.call(commands => commands.execute("echo", "ok")), "ok!")
      ignore(handles["echo"].remove().wait())
      assert_eq(service.call(commands => commands.names()), [])
      ignore(runtime.close().wait())
    })
  }
}

///|
async test "intercepted service effects are undone when their nested caller is disposed" {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let key : @crystarium.ServiceKey[@commands.Commands] = @crystarium.ServiceKey::new(
      "commands",
    )
    let registry = @commands.CommandRegistry::new()
    ignore(runtime.root().install(registry.plugin(key), ()).1.wait())
    let saved : Ref[@crystarium.Context?] = Ref(None)
    let effect : Ref[@lifecycle.EffectHandle?] = Ref(None)
    let plugin : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => {
        saved.val = Some(ctx)
        let (_, handle) = ctx.with_effect(child => {
          ignore(
            child
            .service(key)
            .call(commands => commands.register("echo", input => input)),
          )
        })
        effect.val = Some(handle)
      },
      requires=[{ key: key.id(), required: true, }],
    )
    let scope = runtime.root().intercept(key, { "prefix": "app." })
    let (handle, installed) = scope.install(plugin, ())
    ignore(installed.wait())
    assert_eq(
      saved.val.unwrap().service(key).call(commands => commands.names()),
      ["app.echo"],
    )
    effect.val.unwrap().dispose()
    assert_eq(
      saved.val.unwrap().service(key).call(commands => commands.names()),
      [],
    )
    assert_eq(handle.snapshot().state, @crystarium.State::Active)
    ignore(runtime.close().wait())
  })
}

///|
async test "duplicate registration and stale cleanup leave the current command intact" {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let key : @crystarium.ServiceKey[@commands.Commands] = @crystarium.ServiceKey::new(
      "commands",
    )
    let registry = @commands.CommandRegistry::new()
    ignore(runtime.root().install(registry.plugin(key), ()).1.wait())
    let saved : Ref[@crystarium.Context?] = Ref(None)
    let reader = @crystarium.Plugin::new((ctx, _) => saved.val = Some(ctx), requires=[
      { key: key.id(), required: true, },
    ])
    ignore(runtime.root().install(reader, ()).1.wait())
    let service = saved.val.unwrap().service(key)
    let first = service.call(commands => {
      commands.register("same", input => input + "1")
    })
    let rejected = try {
      ignore(
        service.call(commands => commands.register("same", _ => "duplicate")),
      )
      false
    } catch {
      @commands.DuplicateCommand("same") => true
      error => raise error
    }
    assert_true(rejected)
    assert_eq(service.call(commands => commands.execute("same", "x")), "x1")
    first()
    let second = service.call(commands => {
      commands.register("same", input => input + "2")
    })
    first()
    assert_eq(service.call(commands => commands.names()), ["same"])
    assert_eq(service.call(commands => commands.execute("same", "x")), "x2")
    second()
    assert_eq(service.call(commands => commands.names()), [])
    ignore(runtime.close().wait())
  })
}
