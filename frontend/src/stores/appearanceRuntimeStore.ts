import { create } from "zustand";
import type { WindowMaterial, WindowMaterialCapabilities } from "../lib/windowMaterial";

interface AppearanceRuntimeState {
  capabilities: WindowMaterialCapabilities | null;
  capabilitiesLoaded: boolean;
  /** 实际生效的窗口材质（由后端返回确认；失败/不支持时为 none，避免透明但无效果） */
  effectiveMaterial: WindowMaterial;
  fallbackReason: string | null;
  applying: boolean;
  setCapabilities: (capabilities: WindowMaterialCapabilities | null, loaded: boolean) => void;
  setApplied: (material: WindowMaterial, fallbackReason: string | null) => void;
  setApplying: (applying: boolean) => void;
}

export const useAppearanceRuntimeStore = create<AppearanceRuntimeState>()((set) => ({
  capabilities: null,
  capabilitiesLoaded: false,
  effectiveMaterial: "none",
  fallbackReason: null,
  applying: false,
  setCapabilities: (capabilities, capabilitiesLoaded) => set({ capabilities, capabilitiesLoaded }),
  setApplied: (effectiveMaterial, fallbackReason) => set({ effectiveMaterial, fallbackReason, applying: false }),
  setApplying: (applying) => set({ applying }),
}));