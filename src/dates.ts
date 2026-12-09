/** 日期工具：内部统一用 YYYY-MM-DD 字符串，避免时区问题。 */

const pad = (n: number) => String(n).padStart(2, "0");

export function todayKey(): string {
  const d = new Date();
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function parseKey(key: string): Date {
  const [y, m, d] = key.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function toKey(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function shiftDays(key: string, delta: number): string {
  const d = parseKey(key);
  d.setDate(d.getDate() + delta);
  return toKey(d);
}

const WEEKDAYS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

export function displayDate(key: string): string {
  const d = parseKey(key);
  return `${d.getFullYear()} 年 ${d.getMonth() + 1} 月 ${d.getDate()} 日 ${WEEKDAYS[d.getDay()]}`;
}

export function shortDate(key: string): string {
  const d = parseKey(key);
  return `${d.getMonth() + 1} 月 ${d.getDate()} 日`;
}

export function isToday(key: string): boolean {
  return key === todayKey();
}

/** 返回某月的日期网格（含前后补齐），用于日历。 */
export function monthGrid(year: number, month: number): string[] {
  const first = new Date(year, month, 1);
  const startOffset = first.getDay();
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  const out: string[] = [];
  for (let i = 0; i < startOffset; i++) out.push("");
  for (let d = 1; d <= daysInMonth; d++) {
    out.push(`${year}-${pad(month + 1)}-${pad(d)}`);
  }
  while (out.length % 7 !== 0) out.push("");
  return out;
}
