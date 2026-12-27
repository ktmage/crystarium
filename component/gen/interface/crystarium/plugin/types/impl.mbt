let service_context_layers : Map[Int, Array[String]] = Map([])
let next_service_context_rep : Ref[Int] = Ref(1)

pub fn create_service_context(layers : Array[String]) -> ServiceContext {
  let rep = next_service_context_rep.val
  next_service_context_rep.val += 1
  service_context_layers.set(rep, layers)
  ServiceContext::new(rep)
}

pub fn ServiceContext::layers(self : ServiceContext) -> Array[String] {
  let ServiceContext(rep) = self
  match service_context_layers.get(rep) {
    Some(layers) => layers
    None => []
  }
}

pub fn ServiceContext::dtor(self : ServiceContext) -> Unit {
  let ServiceContext(rep) = self
  service_context_layers.remove(rep)
}
