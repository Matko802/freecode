{
  lib,
  stdenv,
  makeWrapper,
  curl,
  gnutar,
  gzip,
  gnugrep,
  gnused,
  coreutils,
  patchelf,
  glibc,
  jq,
  wayland,
  libxcb,
  alsa-lib,
  libpulseaudio,
  rustPlatform,
}:
let
  picker = rustPlatform.buildRustPackage {
    pname = "opencode-picker";
    version = "0.1.0";
    src = ./picker;
    cargoLock.lockFile = ./picker/Cargo.lock;
  };
  runtimeInputs = [
    curl
    gnutar
    gzip
    gnugrep
    gnused
    coreutils
    patchelf
    jq
  ];
  loader =
    if stdenv.hostPlatform.isAarch64 then
      "${glibc}/lib/ld-linux-aarch64.so.1"
    else
      "${glibc}/lib/ld-linux-x86-64.so.2";
  wrapperArgs = [
    "--prefix"
    "PATH"
    ":"
    "${lib.makeBinPath runtimeInputs}"
    "--prefix"
    "LD_LIBRARY_PATH"
    ":"
    "${lib.makeLibraryPath [ wayland libxcb alsa-lib libpulseaudio ]}"
    "--set"
    "OPENCODE_NIX_LOADER"
    loader
    "--set"
    "OPENCODE_PICKER"
    "${picker}/bin/opencode-picker"
  ];
in
stdenv.mkDerivation {
  pname = "opencode-manager";
  version = "rolling";

  dontUnpack = true;

  nativeBuildInputs = [ makeWrapper ];

  installPhase = ''
    runHook preInstall
    install -Dm755 ${./wrapper/opencode-manager} $out/bin/opencode-manager
    patchShebangs $out/bin/opencode-manager
    wrapProgram $out/bin/opencode-manager ${lib.escapeShellArgs wrapperArgs} --set OPENCODE_MANAGER_MODE 1
    install -Dm755 ${./wrapper/opencode-manager} $out/bin/opencode
    patchShebangs $out/bin/opencode
    wrapProgram $out/bin/opencode ${lib.escapeShellArgs wrapperArgs}
    runHook postInstall
  '';

  meta = with lib; {
    description = "Self-updating OpenCode manager that fetches releases outside the Nix store";
    longDescription = ''
      Installs `opencode-manager` and a thin `opencode` launcher. The manager
      downloads official OpenCode release tarballs from the npm registry into
      `~/.opencode`, checks for updates before each launch, and offers an
      interactive version picker. The OpenCode binary itself is not part of the
      Nix derivation.
    '';
    homepage = "https://opencode.ai";
    downloadPage = "https://www.npmjs.com/package/@opencode/cli-linux-x64";
    license = licenses.mit;
    platforms = [
      "x86_64-linux"
      "aarch64-linux"
    ];
    mainProgram = "opencode-manager";
    maintainers = [ ];
  };
}
