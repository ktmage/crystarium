///|
extern "js" fn enter_project() -> Unit =
  #| () => process.chdir("..")

///|
extern "js" fn read(path : String) -> String =
  #| path => process.getBuiltinModule("node:fs").readFileSync(path, "utf8")

///|
extern "js" fn exists(path : String) -> Bool =
  #| path => process.getBuiltinModule("node:fs").existsSync(path)

///|
extern "js" fn write(path : String, text : String) -> Unit =
  #| (path, text) => {
  #|   const fs = process.getBuiltinModule("node:fs");
  #|   fs.mkdirSync(process.getBuiltinModule("node:path").dirname(path), {recursive: true});
  #|   fs.writeFileSync(path, text);
  #| }

///|
extern "js" fn glob(
  pattern : String,
  cwd~ : String = ".",
) -> FixedArray[String] =
  #| (pattern, cwd) => process.getBuiltinModule("node:fs").globSync(pattern, {
  #|   cwd, exclude: ["**/_build", "**/.mooncakes", "**/node_modules", "**/target", "**/dist"],
  #| }).sort()

///|
extern "js" fn with_temp_dir(f : (String) -> Error?) -> Error? =
  #| f => {
  #|   const fs = process.getBuiltinModule("node:fs");
  #|   const tmp = process.getBuiltinModule("node:os").tmpdir();
  #|   const dir = fs.mkdtempDisposableSync(`${tmp}/crystarium-`);
  #|   try { return f(fs.realpathSync(dir.path)); } finally { dir.remove(); }
  #| }

///|
fn temporary(f : (String) -> Unit raise) -> Unit raise {
  let error = with_temp_dir(dir => {
    try {
      f(dir)
      None
    } catch {
      error => Some(error)
    }
  })
  if error is Some(error) {
    raise error
  }
}

///|
#derive(FromJson)
priv struct Output {
  status : Int32
  stdout : String
  stderr : String
}

///|
extern "js" fn spawn(args : FixedArray[String], timeout : Int32) -> String =
  #| ([file, ...args], timeout) => {
  #|   const {spawnSync} = process.getBuiltinModule("node:child_process");
  #|   const result = spawnSync(file, args, {encoding: "utf8", timeout, maxBuffer: 16 << 20});
  #|   if (result.error) throw result.error;
  #|   if (result.signal) throw new Error(`${file}: ${result.signal}`);
  #|   const {status, stdout, stderr} = result;
  #|   return JSON.stringify({status, stdout, stderr});
  #| }

///|
fn execute(
  args : Array[String],
  timeout~ : Int32 = 120000,
  allow_failure~ : Bool = false,
) -> Output raise {
  let output : Output = @json.from_json(
    @json.parse(spawn(FixedArray::from_array(args), timeout)),
  )
  guard allow_failure || output.status == 0 else {
    fail(
      "\{args.join(" ")} (exit \{output.status})\n\{output.stdout}\{output.stderr}",
    )
  }
  output
}
