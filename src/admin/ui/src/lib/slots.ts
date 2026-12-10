import { createContext, useContext } from 'react';

export interface SlotInfo {
  target: string;
  label: string;
  entry: string;
  width?: number;
  height?: number;
  plugin_name: string;
}

interface SlotsContextValue {
  slots: SlotInfo[];
}

export const SlotsContext = createContext<SlotsContextValue>({ slots: [] });

export function useSlots() {
  return useContext(SlotsContext);
}
