# Maintainer: x3d contributors

pkgname=x3dctl
pkgver=0.1.0
pkgrel=1
pkgdesc='Command-line controller for AMD dual-CCD X3D scheduler preferences'
arch=('x86_64')
url='https://github.com/mqasimca/x3d'
license=('MIT' 'Apache-2.0')
makedepends=('cargo')
source=("${pkgname}-${pkgver}.tar.gz::${url}/archive/refs/tags/v${pkgver}.tar.gz")
sha256sums=('SKIP')

build() {
  cd "${srcdir}/x3d-${pkgver}"
  export RUSTUP_TOOLCHAIN=stable
  cargo build --frozen --release --package x3dctl
}

check() {
  cd "${srcdir}/x3d-${pkgver}"
  export RUSTUP_TOOLCHAIN=stable
  cargo test --frozen --workspace
}

package() {
  cd "${srcdir}/x3d-${pkgver}"
  install -Dm755 target/release/x3dctl "${pkgdir}/usr/bin/x3dctl"
}
