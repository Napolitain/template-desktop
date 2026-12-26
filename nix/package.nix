{
    lib,
    stdenv,
    cmake,
    pkg-config,
    cargo,
    rustc,
    rustPlatform,
    qt6,
    kdePackages,
    openssh,
    util-linux,
    src,
    version,
}:
stdenv.mkDerivation {
    pname = "template-kde";
    inherit src version;

    cargoDeps = rustPlatform.importCargoLock {
        lockFile = ../Cargo.lock;
    };
    nativeBuildInputs = [
        cargo
        rustc
        rustPlatform.cargoSetupHook
        cmake
        pkg-config
        qt6.wrapQtAppsHook
    ];
    buildInputs = [
        qt6.qtbase
        qt6.qtwayland
        qt6.qtsvg
        kdePackages.kstatusnotifieritem
    ];
    cmakeDir = "../linux";
    cmakeFlags = [
        (lib.cmakeFeature "APP_RELEASE_VERSION" version)
    ];

    doCheck = true;
    nativeCheckInputs = [
        openssh
        util-linux
    ];
    checkPhase = ''
        runHook preCheck
        ctest --output-on-failure -LE plasma
        runHook postCheck
    '';

    doInstallCheck = true;
    installCheckPhase = ''
        runHook preInstallCheck
        test "$("$out/bin/template-kde" --version)" = "Template ${version}"
        test -f "$out/share/applications/io.github.napolitain.template.desktop"
        test -f "$out/share/icons/hicolor/scalable/apps/io.github.napolitain.template.svg"
        runHook postInstallCheck
    '';

    meta = {
        description = "Desktop app template for KDE Plasma Wayland";
        homepage = "https://github.com/Napolitain/template-desktop";
        mainProgram = "template-kde";
        platforms = [ "x86_64-linux" ];
    };
}
