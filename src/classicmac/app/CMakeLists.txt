# The Classic Mac OS application. Configure with a Retro68 toolchain
# file (68k, PowerPC or Carbon); RETRO68_SOURCE is the Rust-enabled
# Retro68 source tree (default: ../Retro68 beside this repository).
cmake_minimum_required(VERSION 3.13)
project(JazzMac C CXX)

set(RETRO68_SOURCE ${CMAKE_CURRENT_SOURCE_DIR}/../../../../Retro68 CACHE PATH "Retro68 source tree (branch rust)")
# the source tree's module first: the toolchain's installed copy can be older
list(PREPEND CMAKE_MODULE_PATH ${RETRO68_SOURCE}/Rust/cmake)
include(RustRetro68)

rust_staticlib(jazzmac ${CMAKE_CURRENT_SOURCE_DIR})
add_application(Jazz main.c glue.c jazz.r)
rust_link(Jazz jazzmac)
target_link_libraries(Jazz m)
