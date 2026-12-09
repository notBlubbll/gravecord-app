# Wrapper around the NDK's android.toolchain.cmake that pins the ABI and API level.
# The NDK toolchain reads ANDROID_ABI / ANDROID_PLATFORM as CMake variables only (not
# environment variables), so they are preset here before it is included.
set(ANDROID_ABI "arm64-v8a" CACHE STRING "")
set(ANDROID_PLATFORM "android-26" CACHE STRING "")

if(DEFINED ENV{ANDROID_NDK_HOME})
  set(ANDROID_NDK "$ENV{ANDROID_NDK_HOME}" CACHE PATH "")
elseif(DEFINED ENV{ANDROID_NDK})
  set(ANDROID_NDK "$ENV{ANDROID_NDK}" CACHE PATH "")
endif()

include("${ANDROID_NDK}/build/cmake/android.toolchain.cmake")
