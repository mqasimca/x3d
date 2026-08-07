# Maintainer: x3d contributors

pkgname=x3dctl
pkgver=0.1.0
pkgrel=1
_commit=45b9086d659ff3980f960f5fb31e2c3a8865cab6
pkgdesc='Command-line controller for AMD dual-CCD X3D scheduler preferences'
arch=('x86_64')
url='https://github.com/mqasimca/x3d'
license=('MIT' 'Apache-2.0')
makedepends=('cargo')
source=("${pkgname}-${pkgver}.tar.gz::${url}/archive/${_commit}.tar.gz")
sha256sums=('afb2d8221fc1b262e4f620abab22835a11cb569c2b5f51c2d96e9274c3c4ce4f')

build() {
  cd "${srcdir}/x3d-${_commit}"
  export RUSTUP_TOOLCHAIN=stable
  cargo build --frozen --release --package x3dctl
}

check() {
  cd "${srcdir}/x3d-${_commit}"
  export RUSTUP_TOOLCHAIN=stable
  cargo test --frozen --workspace
}

package() {
  cd "${srcdir}/x3d-${_commit}"
  install -Dm755 target/release/x3dctl "${pkgdir}/usr/bin/x3dctl"
}
