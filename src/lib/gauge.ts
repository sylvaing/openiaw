// Maths des jauges SVG (arc 240°, aiguille), extraites pour être testées.

/** Fraction 0..1 de la valeur dans sa plage, bornée. */
export function gaugeFraction(value: number, min: number, max: number): number {
  if (max <= min) return 0;
  return Math.min(1, Math.max(0, (value - min) / (max - min)));
}

/** Angle de l'aiguille en degrés : arc de 240° de -210° (min) à +30° (max),
 * 0° pointant vers la droite, sens horaire (repère écran SVG). */
export function needleAngle(value: number, min: number, max: number): number {
  return -210 + gaugeFraction(value, min, max) * 240;
}

/** Point sur un cercle pour un angle en degrés (repère écran SVG). */
export function polar(
  cx: number,
  cy: number,
  r: number,
  angleDeg: number,
): { x: number; y: number } {
  const rad = (angleDeg * Math.PI) / 180;
  return { x: cx + r * Math.cos(rad), y: cy + r * Math.sin(rad) };
}

/** Chemin SVG d'un arc de cercle entre deux angles (degrés, croissants). */
export function arcPath(
  cx: number,
  cy: number,
  r: number,
  startDeg: number,
  endDeg: number,
): string {
  const start = polar(cx, cy, r, startDeg);
  const end = polar(cx, cy, r, endDeg);
  const largeArc = endDeg - startDeg > 180 ? 1 : 0;
  return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${r} ${r} 0 ${largeArc} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
}
