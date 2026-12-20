///|
fn Engine::resolve(
  self : Engine,
  instance : Instance,
) -> @dependency.Resolution {
  @dependency.resolve(
    self.scopes,
    self.providers,
    instance.scope,
    instance.definition.requires,
    fn(id, _) {
      match self.instances.get(id) {
        Some(record) =>
          match record.activation {
            Some(activation) => activation.published
            None => false
          }
        None => false
      }
    },
  )
}
