export interface BackgroundLayerProps {
  /** The picture to paint, or null for the acrylic-only desktop backdrop. */
  imageUrl: string | null;
}

/**
 * The single layer that sits behind the whole transparent window: the picture the user chose (or
 * the shipped default) plus one tint over everything. Every part of the shell - sidebar, top bar,
 * content and status bar - paints transparent on top of this, so the transparency covers the
 * entire window instead of only the centre column.
 */
export function BackgroundLayer({ imageUrl }: BackgroundLayerProps) {
  return (
    <div aria-hidden="true" data-testid="background-layer" className="sg-backdrop">
      {imageUrl !== null && (
        <div className="sg-backdrop-image" style={{ backgroundImage: `url("${imageUrl}")` }} />
      )}
      <div className="sg-backdrop-haze" />
    </div>
  );
}
