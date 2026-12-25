desktop_file = i18n.merge_file(
  input: 'io.github.vmkspv.netsleuth.desktop.in',
  output: 'io.github.vmkspv.netsleuth.desktop',
  type: 'desktop',
  po_dir: '../po',
  install: true,
  install_dir: get_option('datadir') / 'applications'
)

desktop_utils = find_program('desktop-file-validate', required: false)
if desktop_utils.found()
  test('Validate desktop file', desktop_utils, args: [desktop_file])
endif

appstream_file = i18n.merge_file(
  input: 'io.github.vmkspv.netsleuth.metainfo.xml.in',
  output: 'io.github.vmkspv.netsleuth.metainfo.xml',
  po_dir: '../po',
  install: true,
  install_dir: get_option('datadir') / 'metainfo'
)

appstreamcli = find_program('appstreamcli', required: false, disabler: true)
test('Validate appstream file', appstreamcli,
     args: ['validate', '--no-net', '--explain', appstream_file])

configure_file(
  input: 'io.github.vmkspv.netsleuth.search-provider.ini.in',
  output: 'io.github.vmkspv.netsleuth.search-provider.ini',
  copy: true,
  install_dir: get_option('datadir') / 'gnome-shell' / 'search-providers'
)

service_conf = configuration_data()
service_conf.set('bindir', get_option('prefix') / get_option('bindir'))
configure_file(
  input: 'io.github.vmkspv.netsleuth.service.in',
  output: 'io.github.vmkspv.netsleuth.service',
  configuration: service_conf,
  install_dir: get_option('datadir') / 'dbus-1' / 'services'
)

subdir('icons')
