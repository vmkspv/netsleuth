gnome = import('gnome')

blueprint = custom_target('blueprint',
  input: files('window.blp', 'planner.blp'),
  output: ['window.ui', 'planner.ui'],
  command: [
    find_program('blueprint-compiler', required: true),
    'batch-compile', '@OUTDIR@', '@CURRENT_SOURCE_DIR@', '@INPUT@'
  ]
)

resources = gnome.compile_resources('netsleuth',
  'netsleuth.gresource.xml',
  gresource_bundle: true,
  dependencies: [blueprint, appstream_file]
)

cargo = [find_program('sh'), files('../build-aux/cargo.sh')]
manifest = ['--manifest-path', meson.project_source_root() / 'Cargo.toml']

if get_option('buildtype') == 'debug'
  profile_args = []
  profile_dir = 'debug'
else
  profile_args = ['--release']
  profile_dir = 'release'
endif

cargo_env = environment()
cargo_env.set('VERSION', meson.project_version())
cargo_env.set('LOCALEDIR', get_option('prefix') / get_option('localedir'))
cargo_env.set('GRESOURCE', resources.full_path())
cargo_env.set('BUILD_ROOT', meson.project_build_root())
cargo_env.set('PROFILE_DIR', profile_dir)

custom_target('netsleuth',
  output: 'netsleuth',
  command: [cargo, '@OUTPUT@', 'build', '--locked', manifest, profile_args],
  env: cargo_env,
  depends: resources,
  build_by_default: true,
  build_always_stale: true,
  console: true,
  install: true,
  install_dir: get_option('bindir')
)

cargo_tests = {
  'Check formatting': ['fmt', manifest, '--check'],
  'Run clippy': ['clippy', '--locked', manifest, '--all-targets', '--', '-D', 'warnings'],
  'Run cargo tests': ['test', '--locked', manifest],
}

foreach name, args : cargo_tests
  test(name, cargo[0],
    args: [cargo[1], '', args],
    env: cargo_env,
    depends: resources,
    timeout: 900,
    is_parallel: false
  )
endforeach
