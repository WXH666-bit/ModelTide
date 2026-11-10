export const defaultRefreshMinutes = 30;
export function validRefreshMinutes(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= 1440;
}
