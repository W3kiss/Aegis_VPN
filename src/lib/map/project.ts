import { MAP_W, MAP_H, LAT_TOP, LAT_BOTTOM } from './geo.generated';

const S = MAP_W / (2 * Math.PI);
const merc = (lat: number) => Math.log(Math.tan(Math.PI / 4 + (lat * Math.PI) / 360));
const Y0 = S * merc(LAT_TOP);

/** lat/lng (degrees) -> fractions 0..1 of the viewBox. Same math as the generated paths. */
export function project(lat: number, lng: number): { x: number; y: number } {
  const la = Math.max(LAT_BOTTOM, Math.min(LAT_TOP, lat));
  const x = (S * ((lng * Math.PI) / 180) + MAP_W / 2) / MAP_W;
  const y = (Y0 - S * merc(la)) / MAP_H;
  return { x, y };
}
