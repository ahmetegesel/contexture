@doc operational operational
  repo: demo
  description: "How to run, build, and test the demo storefront"

@run
  - step: "Start the storefront"
    evidence: "dev"
    detail ::
      npm run dev, then open the storefront port.

@build
  - step: "Build the bundles"
    evidence: "build"
    detail ::
      npm run build.

@test
  - step: "Run the suite"
    evidence: "test"
    detail ::
      npm run test, or one file by name.
