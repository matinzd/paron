Pod::Spec.new do |spec|
  spec.name = 'Greeting'
  spec.version = '1.0'
  spec.summary = 'A screen with resources, for the tests of Paron'
  spec.homepage = 'https://paron.dev'
  spec.license = 'MIT'
  spec.author = 'Paron'
  spec.source = { :git => 'https://github.com/matinzd/paron.git' }
  spec.ios.deployment_target = '15.0'
  spec.swift_version = '5.0'
  spec.source_files = 'Sources/*.swift'
  # In an app without frameworks, a script compiles and copies them.
  spec.resources = 'Resources/*'
end
