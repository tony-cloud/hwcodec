#if defined(_M_IX86) || defined(_M_X64)
#include <mfxvideo.h>
#ifdef HWCODEC_USE_VPL
#include <mfxdispatcher.h>
#endif

#define LOG_MODULE "MFX_SUPPORT"
#include "log.h"

namespace {

bool InitSession() {
#ifdef HWCODEC_USE_VPL
  mfxLoader loader = MFXLoad();
  if (!loader) {
    return false;
  }
  mfxConfig cfg = MFXCreateConfig(loader);
  if (!cfg) {
    MFXUnload(loader);
    return false;
  }

  mfxVariant val{};
  val.Type = MFX_VARIANT_TYPE_U32;
  val.Data.U32 = MFX_IMPL_TYPE_HARDWARE;
  if (MFXSetConfigFilterProperty(
          cfg, reinterpret_cast<const mfxU8 *>("mfxImplDescription.Impl"),
          val) != MFX_ERR_NONE) {
    MFXUnload(loader);
    return false;
  }

  val.Type = MFX_VARIANT_TYPE_U32;
  val.Data.U32 = MFX_ACCEL_MODE_VIA_D3D11;
  if (MFXSetConfigFilterProperty(
          cfg,
          reinterpret_cast<const mfxU8 *>("mfxImplDescription.AccelerationMode"),
          val) != MFX_ERR_NONE) {
    MFXUnload(loader);
    return false;
  }

  mfxStatus sts = MFX_ERR_NOT_FOUND;
  for (mfxU32 impl_idx = 0;; ++impl_idx) {
    mfxImplDescription *impl_desc = nullptr;
    sts = MFXEnumImplementations(loader, impl_idx,
                                 MFX_IMPLCAPS_IMPLDESCSTRUCTURE,
                                 reinterpret_cast<mfxHDL *>(&impl_desc));
    if (sts == MFX_ERR_NOT_FOUND) {
      break;
    }
    if (sts != MFX_ERR_NONE) {
      continue;
    }
    if (impl_desc) {
      MFXDispReleaseImplDescription(loader, impl_desc);
    }

    mfxSession session = nullptr;
    sts = MFXCreateSession(loader, impl_idx, &session);
    if (session) {
      MFXClose(session);
    }
    if (sts == MFX_ERR_NONE) {
      break;
    }
  }
  MFXUnload(loader);
  return sts == MFX_ERR_NONE;
#else
  mfxInitParam mfxparams{};
  mfxIMPL impl = MFX_IMPL_HARDWARE_ANY | MFX_IMPL_VIA_D3D11;
  mfxparams.Implementation = impl;
  mfxparams.Version.Major = 1;
  mfxparams.Version.Minor = 0;
  mfxparams.GPUCopy = MFX_GPUCOPY_OFF;

  mfxSession session = nullptr;
  mfxStatus sts = MFXInitEx(mfxparams, &session);
  if (session) {
    MFXClose(session);
  }
  return sts == MFX_ERR_NONE;
#endif
}

} // namespace

extern "C" {

int mfx_driver_support() noexcept {
  // Never let an exception escape this extern "C" boundary. On some Intel
  // drivers MFX session init may throw (including non-std exceptions);
  // letting it propagate out of C calls std::terminate -> abort ->
  // __fastfail(FATAL_APP_EXIT) (0xc0000409 / subcode 7), crashing the host
  // process during startup hardware-codec probing (rustdesk/rustdesk#15218).
  try {
    return InitSession() ? 0 : -1;
  } catch (const std::exception &e) {
    LOG_ERROR(std::string("mfx_driver_support exception: ") + e.what());
  } catch (...) {
    LOG_ERROR(std::string("mfx_driver_support unknown exception"));
  }
  return -1;
}
} // extern "C"
#else
extern "C" int mfx_driver_support() noexcept { return -1; }
#endif
