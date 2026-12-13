/** Official Helios isotype (public/brand/helios.png) used as a mask, so it takes the text color. */
export function HeliosMark({ size = 16 }: { size?: number }) {
  return <span className="helios-mark" aria-hidden="true" style={{ width: size, height: size }} />;
}
