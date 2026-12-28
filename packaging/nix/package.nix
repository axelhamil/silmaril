{
  lib,
  stdenv,
  cargo-about,
  rustPlatform,
  makeWrapper,
  pkg-config,
  libGL,
  libx11,
  libxcb,
  libxcursor,
  libxi,
  libxkbcommon,
  pipewire,
  vulkan-loader,
  wayland,
}:

let
  root = ../..;
  workspace = (lib.importTOML (root + "/Cargo.toml")).workspace.package;

  # Opened with dlopen, so nothing in the binary points at them.
  runtimeLibraries = [
    libGL
    libx11
    libxcb
    libxcursor
    libxi
    libxkbcommon
    pipewire
    vulkan-loader
    wayland
  ];
in
rustPlatform.buildRustPackage {
  pname = "silmaril";
  inherit (workspace) version;

  src = lib.fileset.toSource {
    inherit root;
    fileset = lib.fileset.unions [
      (root + "/Cargo.toml")
      (root + "/Cargo.lock")
      (root + "/LICENSE")
      (root + "/THIRD_PARTY_NOTICES.md")
      (root + "/apps")
      (root + "/modules")
      (root + "/packages")
      (root + "/packaging")
    ];
  };

  cargoLock.lockFile = root + "/Cargo.lock";

  nativeBuildInputs = [
    cargo-about
  ]
  ++ lib.optionals stdenv.hostPlatform.isLinux [
    makeWrapper
    pkg-config
  ];
  buildInputs = lib.optionals stdenv.hostPlatform.isLinux runtimeLibraries;

  # The tests run in CI; the ones that need a GPU cannot run in the sandbox.
  doCheck = false;

  postPatch = "patchShebangs packaging";

  installPhase = ''
    runHook preInstall
    binary=target/${stdenv.hostPlatform.rust.rustcTarget}/release/silmaril
  ''
  + lib.optionalString stdenv.hostPlatform.isLinux ''
    packaging/linux/install-files.sh "$binary" "$out"
  ''
  + lib.optionalString stdenv.hostPlatform.isDarwin ''
    packaging/macos/bundle.sh "$binary" "$out/Applications"
    mkdir -p "$out/bin"
    ln -s "$out/Applications/Silmaril.app/Contents/MacOS/silmaril" "$out/bin/silmaril"
  ''
  + ''
    runHook postInstall
  '';

  postFixup = lib.optionalString stdenv.hostPlatform.isLinux ''
    wrapProgram "$out/bin/silmaril" \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibraries}
  '';

  meta = {
    inherit (workspace) description homepage;
    license = lib.licenses.mit;
    mainProgram = "silmaril";
    platforms = [
      "x86_64-linux"
      "aarch64-darwin"
    ];
  };
}
