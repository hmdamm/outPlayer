{
  description = "Outplayer — PotPlayer-style native Rust media player built on GTK 4 and libmpv";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
    in {
      packages = forAllSystems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "outplayer";
            version = "1.0.0";
            src = ./../..;
            cargoLock = {
              lockFile = ./../../Cargo.lock;
            };
            nativeBuildInputs = with pkgs; [
              pkg-config
              wrapGAppsHook4
              makeWrapper
            ];
            buildInputs = with pkgs; [
              gtk4
              glib
              cairo
              pango
              graphene
              gdk-pixbuf
              libepoxy
              mpv-unwrapped
              libX11
              libxcb
              libxkbcommon
              wayland
            ];
            postInstall = ''
              APPID=io.github.outplayer.Outplayer
              install -Dm644 data/$APPID.desktop $out/share/applications/$APPID.desktop
              install -Dm644 data/$APPID.metainfo.xml $out/share/metainfo/$APPID.metainfo.xml
              install -Dm644 data/outplayer.1 $out/share/man/man1/outplayer.1
              install -Dm644 data/icons/hicolor/scalable/apps/$APPID.svg \
                $out/share/icons/hicolor/scalable/apps/$APPID.svg
              for sz in 16 24 32 48 64 128 256 512; do
                install -Dm644 data/icons/hicolor/''${sz}x''${sz}/apps/$APPID.png \
                  $out/share/icons/hicolor/''${sz}x''${sz}/apps/$APPID.png
              done
            '';
            meta = with pkgs.lib; {
              description = "PotPlayer-style native Rust media player built on GTK 4, OpenGL and libmpv";
              homepage = "https://github.com/hmdamm/outPlayer";
              license = licenses.gpl3Plus;
              platforms = supportedSystems;
              mainProgram = "outplayer";
            };
          };
        });
    };
}
