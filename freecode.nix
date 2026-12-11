{
  lib,
  stdenv,
  fetchFromGitHub,
  bun,
  makeBinaryWrapper,
  nodejs,
  ripgrep,
  wayland,
  tor,
  curl-impersonate,
  writableTmpDirAsHomeHook,
}:
let
  version = "1.0.2";

  src = fetchFromGitHub {
    owner = "Tazmyan";
    repo = "LarpCode";
    rev = "816bd24a287ebd7dc55fd7fceaaac622822a4705";
    hash = "sha256-tPNEnC6Ya3quvHDylfdQxy24OJxx7o8jTNuuQLcsZps=";
  };

  node_modules =
    finalAttrs:
    stdenv.mkDerivation {
      pname = "larpcode-node_modules";
      inherit (finalAttrs) version src;

      __structuredAttrs = true;
      strictDeps = true;

      impureEnvVars = lib.fetchers.proxyImpureEnvVars ++ [
        "GIT_PROXY_COMMAND"
        "SOCKS_SERVER"
      ];

      nativeBuildInputs = [
        bun
        writableTmpDirAsHomeHook
      ];

      dontConfigure = true;

      buildPhase = ''
        runHook preBuild

        export BUN_INSTALL_CACHE_DIR=$(mktemp -d)
        bun install \
          --filter './' \
          --filter './packages/cli' \
          --filter './packages/app' \
          --frozen-lockfile \
          --ignore-scripts \
          --no-progress

        bun --bun ./nix/scripts/canonicalize-node-modules.ts
        bun --bun ./nix/scripts/normalize-bun-binaries.ts

        runHook postBuild
      '';

      installPhase = ''
        runHook preInstall

        mkdir -p $out
        find . -type d -name node_modules -exec cp -R --parents {} $out \;

        find $out -type f -name '*.exe' -delete

        runHook postInstall
      '';

      dontFixup = true;

      outputHash = "sha256-06EyVgbh6KVTHBDWdRUrsbLOPJATPQQPjKebK+NQPhI=";
      outputHashMode = "recursive";
    };
in
stdenv.mkDerivation (finalAttrs: {
  pname = "freecode";
  inherit version src;

  patches = [ ./freecode-anon.patch ];

  __structuredAttrs = true;
  strictDeps = true;

  node_modules = node_modules finalAttrs;

  nativeBuildInputs = [
    bun
    makeBinaryWrapper
    nodejs
    writableTmpDirAsHomeHook
  ];

  env = {
    OPENCODE_VERSION = finalAttrs.version;
    OPENCODE_CHANNEL = "latest";
    NODE_OPTIONS = "--max-old-space-size=4096";
  };

  configurePhase = ''
    runHook preConfigure

    cp -R "$node_modules"/. .
    patchShebangs node_modules
    patchShebangs packages/*/node_modules

    runHook postConfigure
  '';

  buildPhase = ''
    runHook preBuild

    cd ./packages/cli
    bun --bun ./script/build.ts --single --skip-install
    bun --bun ./script/schema.ts cli.json
    bun --bun ../schema/script/config-schema.ts config.json

    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall

    install -Dm755 dist/cli-*/bin/opencode $out/bin/freecode

    wrapProgram $out/bin/freecode \
      --set OPENCODE_DISABLE_AUTOUPDATE true \
      --set DO_NOT_TRACK 1 \
      --set LARPCODE_FORCE_TOR 1 \
      --set LARPCODE_EGRESS tor \
      --set LARPCODE_CURL_IMPERSONATE ${curl-impersonate}/bin/curl-impersonate \
      --set LARPCODE_TOR_BIN ${tor}/bin/tor \
      --suffix PATH : ${lib.makeBinPath [ ripgrep ]} \
      --prefix LD_LIBRARY_PATH : ${
        lib.makeLibraryPath [
          stdenv.cc.cc
          wayland
        ]
      }

    install -Dm644 cli.json $out/share/freecode/cli.json
    install -Dm644 config.json $out/share/freecode/config.json
    install -Dm644 ../../packages/web/public/theme.json $out/share/freecode/theme.json

    runHook postInstall
  '';

  dontStrip = true;

  passthru.jsonschema = {
    cli = "${finalAttrs.finalPackage}/share/freecode/cli.json";
    config = "${finalAttrs.finalPackage}/share/freecode/config.json";
    theme = "${finalAttrs.finalPackage}/share/freecode/theme.json";
  };

  meta = {
    description = "FreeCode (LarpCode fork) that forces every external connection through Tor";
    homepage = "https://github.com/Tazmyan/LarpCode";
    license = lib.licenses.mit;
    sourceProvenance = with lib.sourceTypes; [ fromSource ];
    platforms = [
      "aarch64-linux"
      "x86_64-linux"
    ];
    mainProgram = "freecode";
  };
})
