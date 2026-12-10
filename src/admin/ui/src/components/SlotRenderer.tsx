import { useSlots } from '../lib/slots';
import { SlotContainer } from './SlotContainer';

/** 按 target 筛选并渲染匹配的插槽 */
export function SlotRenderer({ target, context }: { target: string; context?: Record<string, unknown> }) {
  const { slots } = useSlots();
  const matched = slots.filter(s => s.target === target);
  if (matched.length === 0) return null;
  return (
    <>
      {matched.map(s => (
        <SlotContainer key={s.plugin_name} slot={s} context={context} />
      ))}
    </>
  );
}
