import type {
  GateMoteSeed,
  OrderBlockSnapshot,
  Point2D,
  SearchStockItem,
  SectorItem,
  TicketItem,
  TileItem,
  UniverseStock,
} from "@/types/orderblock";

export function mulberry32(seed: number): () => number {
  let a = seed;
  return function () {
    let t = (a += 0x6d2b79f5);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export const ZERO_X = 66;
export const ZERO_Y = 702.857;
export const NOW_X = 590;
export const GATE_X = 690;

export const SECTORS: SectorItem[] = [
  { s: "BANK", pc: +1.79, up: 10, tot: 11, y: 112 },
  { s: "METAL", pc: +1.63, up: 12, tot: 12, y: 138 },
  { s: "TELECOM", pc: +1.5, up: 3, tot: 3, y: 164 },
  { s: "FMCG", pc: +1.15, up: 11, tot: 13, y: 190 },
  { s: "OIL & GAS", pc: +1.13, up: 8, tot: 8, y: 216 },
  { s: "CHEM", pc: +1.07, up: 2, tot: 3, y: 242 },
  { s: "DEFENCE", pc: +1.07, up: 5, tot: 6, y: 268 },
  { s: "POWER", pc: +1.06, up: 10, tot: 12, y: 294 },
  { s: "IT", pc: +1.05, up: 11, tot: 13, y: 320 },
  { s: "AUTO", pc: +0.81, up: 13, tot: 17, y: 346 },
  { s: "CEMENT", pc: +0.26, up: 2, tot: 4, y: 372 },
  { s: "NBFC", pc: +0.08, up: 11, tot: 17, y: 398 },
  { s: "REALTY", pc: +0.05, up: 5, tot: 6, y: 424 },
  { s: "PHARMA", pc: -0.08, up: 9, tot: 16, y: 806.857 },
  { s: "CONSUMER", pc: -0.66, up: 5, tot: 19, y: 855.02 },
  { s: "INSURANCE", pc: -0.79, up: 3, tot: 7, y: 903.184 },
  { s: "CAP MKTS", pc: -0.86, up: 1, tot: 11, y: 951.347 },
  { s: "NEW-AGE", pc: -1.69, up: 1, tot: 6, y: 999.51 },
  { s: "CAP GOODS", pc: -1.82, up: 3, tot: 16, y: 1047.67 },
  { s: "PSU BANK", pc: -1.83, up: 0, tot: 8, y: 1095.84 },
  { s: "LOGISTICS", pc: -2.99, up: 0, tot: 2, y: 1144 },
];

export const TILES: TileItem[] = [
  // Col 4 Bullish (13..20)
  { col: 4, side: "bu", rk: "13", tk: "GANEO", nm: "Ganeo Consumer", sec: "FMCG", pc: "+2.67%", v: 2.67, ltp: "₹2,060.65", pts: "+53.60", pctl: "p94.0", conv: 80, pips: 4, oi: "+12.6%", bu: "LONG BUILD-UP", dl: "+1.52L", vwap: "2,056.49", ob: "2,052.09–2,061.56", z: "2,060.65", s1: "2,051.15", r1: "2,074.10", r2: "2,084.50", s2: "2,036.80", s3: "2,019.33", s4: "1,997.49", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 20, w: 94, h: 67, ba: 0.39, op: 0.74 },
  { col: 4, side: "bu", rk: "14", tk: "XOVAEL", nm: "Xovael Systems", sec: "IT", pc: "+2.60%", v: 2.6, ltp: "₹1,428.40", pts: "+36.20", pctl: "p93.5", conv: 78, pips: 4, oi: "+10.4%", bu: "LONG BUILD-UP", dl: "+64.1K", vwap: "1,422.15", ob: "1,419.80–1,429.10", z: "1,428.40", s1: "1,418.20", r1: "1,439.50", r2: "1,448.00", rr: "1:2.3", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 93, w: 94, h: 67, ba: 0.37, op: 0.74 },
  { col: 4, side: "bu", rk: "15", tk: "NEOWEN", nm: "Neowen Power", sec: "POWER", pc: "+2.45%", v: 2.45, ltp: "₹614.25", pts: "+14.70", pctl: "p93.0", conv: 76, pips: 4, oi: "+9.8%", bu: "LONG BUILD-UP", dl: "+92.4K", vwap: "611.40", ob: "609.90–614.80", z: "614.25", s1: "608.50", r1: "621.00", r2: "626.40", rr: "1:2.2", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 166, w: 94, h: 65, ba: 0.36, op: 0.74 },
  { col: 4, side: "bu", rk: "16", tk: "ARKAIJO", nm: "Arkaijo Infra", sec: "DEFENCE", pc: "+2.43%", v: 2.43, ltp: "₹942.80", pts: "+22.35", pctl: "p92.5", conv: 75, pips: 4, oi: "+8.9%", bu: "LONG BUILD-UP", dl: "+31.8K", vwap: "939.10", ob: "936.50–943.20", z: "942.80", s1: "934.40", r1: "953.60", r2: "961.90", rr: "1:2.3", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 237, w: 94, h: 65, ba: 0.34, op: 0.74 },
  { col: 4, side: "bu", rk: "17", tk: "GAMOR", nm: "Gamor Agro", sec: "CHEM", pc: "+2.37%", v: 2.37, ltp: "₹1,184.50", pts: "+27.40", pctl: "p92.0", conv: 74, pips: 3, oi: "+8.2%", bu: "LONG BUILD-UP", dl: "+22.5K", vwap: "1,180.05", ob: "1,177.20–1,185.00", z: "1,184.50", s1: "1,174.10", r1: "1,197.20", r2: "1,206.80", rr: "1:2.1", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 308, w: 94, h: 64, ba: 0.32, op: 0.74 },
  { col: 4, side: "bu", rk: "18", tk: "GAKAIHEL", nm: "Gakaihel Petro", sec: "OIL & GAS", pc: "+2.35%", v: 2.35, ltp: "₹778.90", pts: "+17.90", pctl: "p91.5", conv: 73, pips: 3, oi: "+7.6%", bu: "LONG BUILD-UP", dl: "+48.3K", vwap: "775.60", ob: "773.40–779.30", z: "778.90", s1: "771.20", r1: "787.40", r2: "794.10", rr: "1:2.0", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 378, w: 94, h: 64, ba: 0.31, op: 0.74 },
  { col: 4, side: "bu", rk: "19", tk: "BEXOR", nm: "Bexor Finserv", sec: "BANK", pc: "+2.30%", v: 2.3, ltp: "₹1,692.15", pts: "+38.05", pctl: "p91.0", conv: 72, pips: 3, oi: "+7.1%", bu: "LONG BUILD-UP", dl: "+55.0K", vwap: "1,686.40", ob: "1,683.10–1,692.90", z: "1,692.15", s1: "1,679.50", r1: "1,708.20", r2: "1,720.40", rr: "1:2.2", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 448, w: 94, h: 64, ba: 0.29, op: 0.74 },
  { col: 4, side: "bu", rk: "20", tk: "WENUM", nm: "Wenum Telecom", sec: "TELECOM", pc: "+2.25%", v: 2.25, ltp: "₹518.60", pts: "+11.40", pctl: "p90.5", conv: 71, pips: 3, oi: "+6.8%", bu: "LONG BUILD-UP", dl: "+1.14L", vwap: "516.30", ob: "514.80–519.00", z: "518.60", s1: "513.20", r1: "525.10", r2: "530.40", rr: "1:2.2", rule: "NOT PICKED · outside top 3 bulls", x: 810, y: 518, w: 94, h: 64, ba: 0.27, op: 0.74 },

  // Col 4 Bearish (13..20)
  { col: 4, side: "be", rk: "13", tk: "PRAGA", nm: "Praga Capital", sec: "CAP MKTS", pc: "−2.54%", v: -2.54, ltp: "₹864.20", pts: "−22.50", pctl: "p6.0", conv: 80, pips: 4, oi: "+9.4%", bu: "SHORT BUILD-UP", dl: "−38.1K", vwap: "868.90", ob: "863.80–866.40", z: "865.10", s1: "854.60", r1: "873.50", s2: "846.20", rr: "1:2.4", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 610, w: 94, h: 68, ba: 0.39, op: 0.74 },
  { col: 4, side: "be", rk: "14", tk: "FINBEX", nm: "Finbex Insurance", sec: "INSURANCE", pc: "−2.47%", v: -2.47, ltp: "₹432.10", pts: "−10.95", pctl: "p6.5", conv: 78, pips: 4, oi: "+8.7%", bu: "SHORT BUILD-UP", dl: "−29.4K", vwap: "434.80", ob: "431.90–433.60", z: "432.75", s1: "427.10", r1: "436.90", s2: "422.80", rr: "1:2.3", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 684, w: 94, h: 67, ba: 0.37, op: 0.74 },
  { col: 4, side: "be", rk: "15", tk: "ORVA", nm: "Orva Pharma", sec: "PHARMA", pc: "−2.38%", v: -2.38, ltp: "₹1,290.45", pts: "−31.45", pctl: "p7.0", conv: 76, pips: 4, oi: "+8.1%", bu: "SHORT BUILD-UP", dl: "−19.2K", vwap: "1,296.30", ob: "1,289.90–1,293.80", z: "1,291.85", s1: "1,277.40", r1: "1,303.20", s2: "1,266.50", rr: "1:2.2", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 757, w: 94, h: 66, ba: 0.36, op: 0.74 },
  { col: 4, side: "be", rk: "16", tk: "ZENGAEL", nm: "Zengael Retail", sec: "CONSUMER", pc: "−2.22%", v: -2.22, ltp: "₹712.80", pts: "−16.20", pctl: "p7.5", conv: 74, pips: 3, oi: "+7.5%", bu: "SHORT BUILD-UP", dl: "−44.6K", vwap: "716.10", ob: "712.40–714.90", z: "713.65", s1: "705.20", r1: "720.40", s2: "698.90", rr: "1:2.2", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 829, w: 94, h: 65, ba: 0.34, op: 0.74 },
  { col: 4, side: "be", rk: "17", tk: "HELKAI", nm: "Helkai Logistics", sec: "LOGISTICS", pc: "−2.17%", v: -2.17, ltp: "₹319.40", pts: "−7.10", pctl: "p8.0", conv: 73, pips: 3, oi: "+7.1%", bu: "SHORT BUILD-UP", dl: "−51.2K", vwap: "321.15", ob: "319.10–320.50", z: "319.80", s1: "315.90", r1: "323.10", s2: "312.60", rr: "1:2.1", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 900, w: 94, h: 64, ba: 0.32, op: 0.74 },
  { col: 4, side: "be", rk: "18", tk: "WENVA", nm: "Wenva PSU Bank", sec: "PSU BANK", pc: "−2.15%", v: -2.15, ltp: "₹248.75", pts: "−5.45", pctl: "p8.5", conv: 72, pips: 3, oi: "+6.8%", bu: "SHORT BUILD-UP", dl: "−1.25L", vwap: "250.10", ob: "248.50–249.60", z: "249.05", s1: "245.80", r1: "251.40", s2: "243.10", rr: "1:2.1", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 970, w: 94, h: 64, ba: 0.31, op: 0.74 },
  { col: 4, side: "be", rk: "19", tk: "WENCO", nm: "Wenco Heavy", sec: "CAP GOODS", pc: "−2.13%", v: -2.13, ltp: "₹1,945.30", pts: "−42.35", pctl: "p9.0", conv: 71, pips: 3, oi: "+6.4%", bu: "SHORT BUILD-UP", dl: "−16.8K", vwap: "1,953.80", ob: "1,944.60–1,949.50", z: "1,947.05", s1: "1,926.40", r1: "1,962.80", s2: "1,910.20", rr: "1:2.2", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 1040, w: 94, h: 64, ba: 0.29, op: 0.74 },
  { col: 4, side: "be", rk: "20", tk: "YALU", nm: "Yalu Consumer", sec: "CONSUMER", pc: "−2.03%", v: -2.03, ltp: "₹642.50", pts: "−13.30", pctl: "p9.5", conv: 70, pips: 3, oi: "+5.9%", bu: "SHORT BUILD-UP", dl: "−24.9K", vwap: "645.20", ob: "642.10–643.90", z: "643.00", s1: "636.10", r1: "648.80", s2: "630.50", rr: "1:2.1", rule: "NOT PICKED · outside top 3 bears", x: 810, y: 1110, w: 94, h: 62, ba: 0.27, op: 0.74 },

  // Col 3 Bullish (08..12)
  { col: 3, side: "bu", rk: "08", tk: "PRAQUAZEN", nm: "Praquazen Labs", sec: "CHEM", pc: "+3.23%", v: 3.23, ltp: "₹1,842.30", pts: "+57.65", pctl: "p96.5", conv: 86, pips: 4, oi: "+13.1%", bu: "LONG BUILD-UP", dl: "+34.2K", vwap: "1,834.90", ob: "1,831.50–1,843.10", z: "1,842.30", s1: "1,830.80", r1: "1,858.40", r2: "1,871.20", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 910, y: 20, w: 114, h: 111, ba: 0.48, op: 0.82 },
  { col: 3, side: "bu", rk: "09", tk: "PRARIV", nm: "Prariv Steel", sec: "METAL", pc: "+3.09%", v: 3.09, ltp: "₹745.60", pts: "+22.35", pctl: "p96.0", conv: 85, pips: 4, oi: "+12.4%", bu: "LONG BUILD-UP", dl: "+81.6K", vwap: "742.10", ob: "740.20–746.10", z: "745.60", s1: "740.10", r1: "753.40", r2: "759.80", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 910, y: 137, w: 114, h: 109, ba: 0.46, op: 0.82 },
  { col: 3, side: "bu", rk: "10", tk: "ARRIVUM", nm: "Arrivum Bank", sec: "BANK", pc: "+3.01%", v: 3.01, ltp: "₹1,124.85", pts: "+32.85", pctl: "p95.5", conv: 84, pips: 4, oi: "+11.9%", bu: "LONG BUILD-UP", dl: "+1.08L", vwap: "1,119.40", ob: "1,117.10–1,125.40", z: "1,124.85", s1: "1,116.90", r1: "1,136.20", r2: "1,145.10", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 910, y: 252, w: 114, h: 108, ba: 0.44, op: 0.82 },
  { col: 3, side: "bu", rk: "11", tk: "SOLKAI", nm: "Solkai Energy", sec: "POWER", pc: "+2.86%", v: 2.86, ltp: "₹489.20", pts: "+13.60", pctl: "p95.0", conv: 82, pips: 4, oi: "+11.2%", bu: "LONG BUILD-UP", dl: "+67.4K", vwap: "486.80", ob: "485.40–489.60", z: "489.20", s1: "485.10", r1: "494.90", r2: "499.40", rr: "1:2.4", rule: "NOT PICKED · outside top 3 bulls", x: 910, y: 366, w: 114, h: 106, ba: 0.42, op: 0.82 },
  { col: 3, side: "bu", rk: "12", tk: "SOLHELBEX", nm: "Solhelbex Tech", sec: "IT", pc: "+2.73%", v: 2.73, ltp: "₹2,534.70", pts: "+67.35", pctl: "p94.5", conv: 81, pips: 4, oi: "+10.8%", bu: "LONG BUILD-UP", dl: "+27.9K", vwap: "2,526.10", ob: "2,521.40–2,535.60", z: "2,534.70", s1: "2,520.20", r1: "2,554.80", r2: "2,571.00", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 910, y: 478, w: 114, h: 104, ba: 0.41, op: 0.82 },

  // Col 3 Bearish (08..12)
  { col: 3, side: "be", rk: "08", tk: "SOLCOTER", nm: "Solcoter Tech", sec: "NEW-AGE", pc: "−3.03%", v: -3.03, ltp: "₹912.40", pts: "−28.50", pctl: "p3.5", conv: 85, pips: 4, oi: "+10.2%", bu: "SHORT BUILD-UP", dl: "−41.3K", vwap: "917.80", ob: "912.90–916.20", z: "914.55", s1: "903.10", r1: "923.40", s2: "894.50", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bears", x: 910, y: 610, w: 114, h: 110, ba: 0.48, op: 0.82 },
  { col: 3, side: "be", rk: "09", tk: "YAKAIWEN", nm: "Yakaiwen Bank", sec: "PSU BANK", pc: "−2.98%", v: -2.98, ltp: "₹178.35", pts: "−5.48", pctl: "p4.0", conv: 84, pips: 4, oi: "+9.9%", bu: "SHORT BUILD-UP", dl: "−1.82L", vwap: "179.40", ob: "178.40–179.10", z: "178.75", s1: "176.20", r1: "180.60", s2: "174.10", rr: "1:2.4", rule: "NOT PICKED · outside top 3 bears", x: 910, y: 726, w: 114, h: 109, ba: 0.46, op: 0.82 },
  { col: 3, side: "be", rk: "10", tk: "HELJO", nm: "Heljo Engineering", sec: "CAP GOODS", pc: "−2.89%", v: -2.89, ltp: "₹1,456.80", pts: "−43.35", pctl: "p4.5", conv: 83, pips: 4, oi: "+9.5%", bu: "SHORT BUILD-UP", dl: "−24.6K", vwap: "1,464.50", ob: "1,457.20–1,462.10", z: "1,459.65", s1: "1,441.20", r1: "1,472.40", s2: "1,427.80", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bears", x: 910, y: 841, w: 114, h: 108, ba: 0.44, op: 0.82 },
  { col: 3, side: "be", rk: "11", tk: "LUYAYA", nm: "Luyaya Freight", sec: "LOGISTICS", pc: "−2.82%", v: -2.82, ltp: "₹392.60", pts: "−11.40", pctl: "p5.0", conv: 82, pips: 4, oi: "+9.1%", bu: "SHORT BUILD-UP", dl: "−33.4K", vwap: "394.90", ob: "392.80–394.30", z: "393.55", s1: "388.40", r1: "397.20", s2: "384.60", rr: "1:2.4", rule: "NOT PICKED · outside top 3 bears", x: 910, y: 955, w: 114, h: 107, ba: 0.42, op: 0.82 },
  { col: 3, side: "be", rk: "12", tk: "JOXO", nm: "Joxo Markets", sec: "CAP MKTS", pc: "−2.76%", v: -2.76, ltp: "₹1,168.90", pts: "−33.15", pctl: "p5.5", conv: 81, pips: 4, oi: "+8.8%", bu: "SHORT BUILD-UP", dl: "−28.7K", vwap: "1,175.40", ob: "1,169.30–1,173.80", z: "1,171.55", s1: "1,156.80", r1: "1,182.10", s2: "1,145.90", rr: "1:2.4", rule: "NOT PICKED · outside top 3 bears", x: 910, y: 1068, w: 114, h: 104, ba: 0.41, op: 0.82 },

  // Col 2 Bullish (04..07)
  { col: 2, side: "bu", rk: "04", tk: "VARIVHEL", nm: "Varivhel Motors", sec: "AUTO", pc: "+3.82%", v: 3.82, ltp: "₹1,286.45", pts: "+47.35", pctl: "p98.4", conv: 91, pips: 5, oi: "+14.8%", bu: "LONG BUILD-UP", dl: "+58.2K", vwap: "1,280.10", ob: "1,278.40–1,287.10", z: "1,286.45", s1: "1,277.80", r1: "1,298.90", r2: "1,308.60", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 1030, y: 20, w: 132, h: 139, ba: 0.54, op: 0.9 },
  { col: 2, side: "bu", rk: "05", tk: "HELLUGA", nm: "Helluga Metals", sec: "METAL", pc: "+3.79%", v: 3.79, ltp: "₹694.15", pts: "+25.35", pctl: "p98.0", conv: 90, pips: 5, oi: "+14.1%", bu: "LONG BUILD-UP", dl: "+1.24L", vwap: "690.50", ob: "689.10–694.60", z: "694.15", s1: "688.70", r1: "701.80", r2: "707.90", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 1030, y: 165, w: 132, h: 138, ba: 0.53, op: 0.9 },
  { col: 2, side: "bu", rk: "06", tk: "KAIZENCO", nm: "Kaizenco Defence", sec: "DEFENCE", pc: "+3.54%", v: 3.54, ltp: "₹2,318.90", pts: "+79.30", pctl: "p97.5", conv: 89, pips: 4, oi: "+13.6%", bu: "LONG BUILD-UP", dl: "+39.4K", vwap: "2,308.20", ob: "2,304.50–2,319.80", z: "2,318.90", s1: "2,303.40", r1: "2,340.50", r2: "2,357.20", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 1030, y: 309, w: 132, h: 135, ba: 0.51, op: 0.9 },
  { col: 2, side: "bu", rk: "07", tk: "XOQUAZEN", nm: "Xoquazen Bank", sec: "BANK", pc: "+3.37%", v: 3.37, ltp: "₹1,562.40", pts: "+50.95", pctl: "p97.0", conv: 87, pips: 4, oi: "−6.4%", bu: "SHORT COVERING", dl: "+84.1K", vwap: "1,554.90", ob: "1,551.80–1,563.10", z: "1,562.40", s1: "1,551.10", r1: "1,578.20", r2: "1,590.40", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bulls", x: 1030, y: 450, w: 132, h: 132, ba: 0.49, op: 0.9 },

  // Col 2 Bearish (04..07)
  { col: 2, side: "be", rk: "04", tk: "QUABEXRIV", nm: "Quabexriv Infra", sec: "CAP GOODS", pc: "−3.98%", v: -3.98, ltp: "₹528.90", pts: "−21.95", pctl: "p1.6", conv: 91, pips: 5, oi: "+11.8%", bu: "SHORT BUILD-UP", dl: "−49.8K", vwap: "532.40", ob: "529.30–531.60", z: "530.45", s1: "523.10", r1: "535.90", s2: "517.80", rr: "1:2.7", rule: "NOT PICKED · outside top 3 bears", x: 1030, y: 610, w: 132, h: 144, ba: 0.54, op: 0.9 },
  { col: 2, side: "be", rk: "05", tk: "NEORIVXO", nm: "Neorivxo Energy", sec: "CAP GOODS", pc: "−3.38%", v: -3.38, ltp: "₹1,092.15", pts: "−38.20", pctl: "p2.0", conv: 89, pips: 4, oi: "−7.2%", bu: "LONG UNWINDING", dl: "−31.5K", vwap: "1,098.60", ob: "1,093.10–1,096.80", z: "1,094.95", s1: "1,081.40", r1: "1,105.20", s2: "1,071.10", rr: "1:2.6", rule: "NOT PICKED · outside top 3 bears", x: 1030, y: 760, w: 132, h: 136, ba: 0.53, op: 0.9 },
  { col: 2, side: "be", rk: "06", tk: "NEONEOCO", nm: "Neoneoco Finance", sec: "CAP MKTS", pc: "−3.16%", v: -3.16, ltp: "₹748.60", pts: "−24.45", pctl: "p2.5", conv: 88, pips: 4, oi: "+10.9%", bu: "SHORT BUILD-UP", dl: "−45.2K", vwap: "752.80", ob: "749.20–751.90", z: "750.55", s1: "740.90", r1: "757.80", s2: "733.40", rr: "1:2.6", rule: "NOT PICKED · outside top 3 bears", x: 1030, y: 902, w: 132, h: 132, ba: 0.51, op: 0.9 },
  { col: 2, side: "be", rk: "07", tk: "JOIXUM", nm: "Joixum Freight", sec: "LOGISTICS", pc: "−3.09%", v: -3.09, ltp: "₹412.75", pts: "−13.15", pctl: "p3.0", conv: 86, pips: 4, oi: "−5.8%", bu: "LONG UNWINDING", dl: "−27.9K", vwap: "415.30", ob: "413.10–414.80", z: "413.95", s1: "408.20", r1: "418.10", s2: "404.10", rr: "1:2.5", rule: "NOT PICKED · outside top 3 bears", x: 1030, y: 1040, w: 132, h: 132, ba: 0.49, op: 0.9 },

  // Col 1 Bullish Picks (01..03)
  { col: 1, side: "bu", pk: true, rk: "01", mg: "VM", tk: "VALUGA", nm: "Valuga Metals", sec: "METAL", pc: "+5.09%", v: 5.09, ltp: "₹390.55", pts: "+18.90", pctl: "p99.8", conv: 97, pips: 4, oi: "+15.6%", bu: "LONG BUILD-UP", dl: "+40.2K", vwap: "389.76", ob: "388.93–390.72", z: "390.55", s1: "388.75", r1: "393.10", r2: "395.05", s2: "386.03", s3: "382.72", s4: "378.58", rr: "1:2.5", rule: "PICK · BULLISH #1", x: 1168, y: 20, w: 172, h: 230, ba: 0.59, op: 1, obTop: 127, obH: 55 },
  { col: 1, side: "bu", pk: true, rk: "02", mg: "OC", tk: "ORAR", nm: "Orar Bank", sec: "BANK", pc: "+4.59%", v: 4.59, ltp: "₹2,072.98", pts: "+90.93", pctl: "p99.4", conv: 96, pips: 5, oi: "+14.3%", bu: "LONG BUILD-UP", dl: "+77.8K", vwap: "2,068.10", ob: "2,065.40–2,073.40", z: "2,073.00", s1: "2,063.40", r1: "2,086.55", r2: "2,096.95", rr: "1:2.5", rule: "PICK · BULLISH #2", x: 1168, y: 256, w: 172, h: 164, ba: 0.58, op: 1, obTop: 88, obH: 40 },
  { col: 1, side: "bu", pk: true, rk: "03", mg: "GB", tk: "GAUM", nm: "Gaum Industries", sec: "OIL & GAS", pc: "+3.85%", v: 3.85, ltp: "₹5,005.77", pts: "+185.47", pctl: "p98.9", conv: 94, pips: 5, oi: "+15.2%", bu: "LONG BUILD-UP", dl: "+2.09L", vwap: "4,992.40", ob: "4,986.20–5,006.90", z: "5,005.75", s1: "4,982.70", r1: "5,038.50", r2: "5,063.70", rr: "1:2.5", rule: "PICK · BULLISH #3", x: 1168, y: 426, w: 172, h: 156, ba: 0.56, op: 1, obTop: 84, obH: 38 },

  // Col 1 Bearish Picks (01..03)
  { col: 1, side: "be", pk: true, rk: "01", mg: "QD", tk: "QUALU", nm: "Qualu Digital", sec: "NEW-AGE", pc: "−5.68%", v: -5.68, ltp: "₹57.63", pts: "−3.47", pctl: "P0.2", conv: 97, pips: 4, oi: "+12.1%", bu: "SHORT BUILD-UP", dl: "−26.0K", vwap: "57.92", ob: "57.69–57.84", z: "57.75", s1: "57.25", r1: "58.10", s2: "56.75", rr: "1:2.9", rule: "PICK · BEARISH #1", x: 1168, y: 610, w: 172, h: 230, ba: 0.59, op: 1, obTop: 120, obH: 52 },
  { col: 1, side: "be", pk: true, rk: "02", mg: "BI", tk: "BEXQUADRA", nm: "Bexquadra Infra", sec: "CAP GOODS", pc: "−4.55%", v: -4.55, ltp: "₹287.39", pts: "−13.71", pctl: "P0.6", conv: 96, pips: 5, oi: "+12.6%", bu: "SHORT BUILD-UP", dl: "−56.2K", vwap: "288.90", ob: "287.71–288.45", z: "288.10", s1: "285.40", r1: "289.65", s2: "283.75", rr: "1:2.8", rule: "PICK · BEARISH #2", x: 1168, y: 846, w: 172, h: 163, ba: 0.58, op: 1, obTop: 86, obH: 40 },
  { col: 1, side: "be", pk: true, rk: "03", mg: "KF", tk: "KAISOLDRA", nm: "Kaisoldra Holdings", sec: "PSU BANK", pc: "−4.38%", v: -4.38, ltp: "₹3,319.30", pts: "−151.90", pctl: "P1.1", conv: 94, pips: 5, oi: "+12.0%", bu: "SHORT BUILD-UP", dl: "−1.11L", vwap: "3,335.40", ob: "3,323.03–3,331.58", z: "3,327.30", s1: "3,296.10", r1: "3,345.15", s2: "3,277.30", rr: "1:2.8", rule: "PICK · BEARISH #3", x: 1168, y: 1015, w: 172, h: 157, ba: 0.56, op: 1, obTop: 82, obH: 38 },
];

export const EXTRA_STOCKS: SearchStockItem[] = [
  { tk: "VAZEN", nm: "Vazen Bank", sec: "BANK", pc: "+1.39%", side: "bu", status: "HERD", pk: false },
  { tk: "VASOLPRA", nm: "Vasolpra Finance", sec: "NBFC", pc: "+0.94%", side: "bu", status: "HERD", pk: false },
];

export const TICKETS: TicketItem[] = [
  {
    side: "buy", rank: "p1", hero: true, top: 20, h: 230, bridgeY: 125,
    sc: "25,229,140", hi: "124,255,196", hot: "201,255,233", grad: "#0E7A49",
    mg: "VM", tk: "VALUGA", nm: "Valuga Metals", pill: "BULLISH", conv: 97, pips: 4,
    pc: "+5.09%", ltp: "₹390.55", pts: "+18.90", bu: "LONG BUILD-UP", oi: "+15.6%", dl: "+40.2", dlUnit: "K",
    plan: [
      { cls: "sl", k: "S1", v: "388.75" },
      { cls: "en", k: "ZONE", v: "390.55–390.55" },
      { cls: "t1", k: "R1", v: "393.10" },
      { cls: "t2", k: "R2", v: "395.05" },
      { cls: "rr kabs", k: "RISK 0.46%", v: "1:2.5" },
    ],
    rr: { r0w: 28.57, mw: 0, r1l: 28.57, r1w: 71.43, tk1: 28.57, tk2: 69.05 },
    chart: {
      w: 316, h: 147, cw: 452, ch: 210, ob: { l: 170, t: 40.7, w: 146, h: 11.27, tl: 4, tt: 13.5 },
      rls: [{ t: 42, w: 69, d: 872.1 }, { t: 45, w: 68, d: 860.4 }, { t: 49, w: 42, d: 802.8 }],
      pos: [
        { t: 13.44, h: 28.33, bg: "rgba(25,229,140,.15)", bc: "rgba(25,229,140,.6)" },
        { t: 41.77, h: 11.33, bg: "rgba(255,176,32,.13)", bc: "rgba(255,176,32,.55)" },
      ],
      svg: `<rect x="284" y="42" width="28" height="1" fill="rgba(255,255,255,.10)"/><path d="M284 42.5H312M284 41.5H312" stroke="rgba(255,255,255,.55)" stroke-width="1" fill="none"/><path d="M284 13.5H315" stroke="rgb(25,229,140)" stroke-width="1" fill="none"/><path d="M284 26.5H315" stroke="rgba(124,255,196,.9)" stroke-dasharray="1 2" stroke-width="1" fill="none"/><path d="M284 53.5H315" stroke="rgba(255,176,32,.95)" stroke-dasharray="4 3" stroke-width="1" fill="none"/><path d="M234 13.5L236 9" stroke="rgba(124,255,196,.75)" stroke-width="1" fill="none"/><path d="M234 26.5L236 25" stroke="rgba(124,255,196,.75)" stroke-width="1" fill="none"/><path d="M234.5 42.5V40" stroke="rgba(255,255,255,.7)" stroke-width="1" fill="none"/>`,
      mlabs: [
        { cls: "k-T2", l: 236, t: 1, k: "R2", v: "395.05" },
        { cls: "k-T1", l: 236, t: 17, k: "R1", v: "393.10" },
        { cls: "k-E", l: 204, t: 40, k: "Z", v: "390.55" },
        { cls: "k-SL", l: 236, t: 56, k: "S1", v: "388.75" },
      ],
      lp: { l: 284, t: 41.77 }, lgTop: "3px", lgBot: "auto", lgLeft: "27px", lgMax: "252px",
    },
  },
  {
    side: "buy", rank: "p2", hero: false, top: 256, h: 164, bridgeY: 328,
    sc: "25,229,140", hi: "124,255,196", hot: "201,255,233", grad: "#0E7A49",
    mg: "OC", tk: "ORAR", nm: "Orar Bank", pill: "BULLISH", conv: 96, pips: 5,
    pc: "+4.59%", ltp: "₹2,072.98", pts: "+90.93", bu: "LONG BUILD-UP", oi: "+14.3%", dl: "+77.8", dlUnit: "K",
    stripTop: 116, infoH: 103,
    strip: [
      [{ cls: "en", k: "ZONE", v: "2,072.98–2,072.98" }, { cls: "sl", k: "S1", v: "2,063.40" }],
      [{ cls: "t1", k: "R1", v: "2,086.55" }, { cls: "t2", k: "R2", v: "2,096.95" }, { cls: "rr", k: "R:R", v: "1:2.5" }],
    ],
    chart: {
      w: 312, h: 102, cw: 446, ch: 146, ob: { l: 162, t: 30.72, w: 150, h: 7.5, tl: 4, tt: 9.5 },
      rls: [{ t: 32, w: 44, d: 818.2 }, { t: 35, w: 99, d: 1189.6 }],
      svg: `<rect x="286" y="31" width="22" height="1" fill="rgba(255,255,255,.10)"/><path d="M286 31.5H308M286 30.5H308" stroke="rgba(255,255,255,.55)" stroke-width="1" fill="none"/><path d="M286 13.5H311" stroke="rgb(25,229,140)" stroke-width="1" fill="none"/><path d="M286 21.5H311" stroke="rgba(124,255,196,.9)" stroke-dasharray="1 2" stroke-width="1" fill="none"/><path d="M286 39.5H311" stroke="rgba(255,176,32,.95)" stroke-dasharray="4 3" stroke-width="1" fill="none"/><path d="M246.5 13.5V17" stroke="rgba(124,255,196,.75)" stroke-width="1" fill="none"/><path d="M246.5 21.5V17" stroke="rgba(124,255,196,.75)" stroke-width="1" fill="none"/><path d="M246.5 39.5V49" stroke="rgba(255,176,32,.8)" stroke-width="1" fill="none"/>`,
      mlabs: [
        { cls: "k-T2", l: 204, t: 1, k: "R2", v: "2,096.95" },
        { cls: "k-T1", l: 204, t: 17, k: "R1", v: "2,086.55" },
        { cls: "k-E", l: 204, t: 33, k: "Z", v: "2,073.00" },
        { cls: "k-SL", l: 204, t: 49, k: "S1", v: "2,063.40" },
      ],
      lp: { l: 286, t: 31.44 }, lgTop: "3px", lgBot: "auto", lgLeft: "6px", lgMax: "275px",
    },
  },
  {
    side: "buy", rank: "p3", hero: false, top: 426, h: 156, bridgeY: 494,
    sc: "25,229,140", hi: "124,255,196", hot: "201,255,233", grad: "#0E7A49",
    mg: "GB", tk: "GAUM", nm: "Gaum Industries", pill: "BULLISH", conv: 94, pips: 5,
    pc: "+3.85%", ltp: "₹5,005.77", pts: "+185.47", bu: "LONG BUILD-UP", oi: "+15.2%", dl: "+2.09", dlUnit: "L",
    stripTop: 108, infoH: 95,
    strip: [
      [{ cls: "en", k: "ZONE", v: "5,005.77–5,005.77" }, { cls: "sl", k: "S1", v: "4,982.70" }],
      [{ cls: "t1", k: "R1", v: "5,038.50" }, { cls: "t2", k: "R2", v: "5,063.70" }, { cls: "rr", k: "R:R", v: "1:2.5" }],
    ],
    chart: {
      w: 312, h: 94, cw: 446, ch: 134, ob: { l: 162, t: 28.75, w: 150, h: 6.75, tl: 4, tt: 8.75 },
      rls: [{ t: 29, w: 98, d: 900.9 }, { t: 33, w: 65, d: 799.2 }],
      svg: `<rect x="286" y="29" width="22" height="1" fill="rgba(255,255,255,.10)"/><path d="M286 29.5H308M286 28.5H308" stroke="rgba(255,255,255,.55)" stroke-width="1" fill="none"/><path d="M286 12.5H311" stroke="rgb(25,229,140)" stroke-width="1" fill="none"/><path d="M286 20.5H311" stroke="rgba(124,255,196,.9)" stroke-dasharray="1 2" stroke-width="1" fill="none"/><path d="M286 36.5H311" stroke="rgba(255,176,32,.95)" stroke-dasharray="4 3" stroke-width="1" fill="none"/><path d="M246.5 12.5V17" stroke="rgba(124,255,196,.75)" stroke-width="1" fill="none"/><path d="M246.5 20.5V17" stroke="rgba(124,255,196,.75)" stroke-width="1" fill="none"/><path d="M246.5 29.5V33" stroke="rgba(255,255,255,.7)" stroke-width="1" fill="none"/><path d="M246.5 36.5V49" stroke="rgba(255,176,32,.8)" stroke-width="1" fill="none"/>`,
      mlabs: [
        { cls: "k-T2", l: 204, t: 1, k: "R2", v: "5,063.70" },
        { cls: "k-T1", l: 204, t: 17, k: "R1", v: "5,038.50" },
        { cls: "k-E", l: 204, t: 33, k: "Z", v: "5,005.75" },
        { cls: "k-SL", l: 204, t: 49, k: "S1", v: "4,982.70" },
      ],
      lp: { l: 286, t: 29.4 }, lgTop: "3px", lgBot: "auto", lgLeft: "6px", lgMax: "275px",
    },
  },
  {
    side: "sell", rank: "p1", hero: true, top: 610, h: 230, bridgeY: 715,
    sc: "255,59,92", hi: "255,154,168", hot: "255,211,220", grad: "#A3172E",
    mg: "QD", tk: "QUALU", nm: "Qualu Digital", pill: "BEARISH", conv: 97, pips: 4,
    pc: "−5.68%", ltp: "₹57.63", pts: "−3.47", pctl: "P0.2", bu: "SHORT BUILD-UP", oi: "+12.1%", dl: "−26.0", dlUnit: "K",
    plan: [
      { cls: "sl", k: "R1", v: "58.10" },
      { cls: "en", k: "ZONE", v: "57.69–57.84" },
      { cls: "t1", k: "S1", v: "57.25" },
      { cls: "t2", k: "S2", v: "56.75" },
      { cls: "rr kabs", k: "RISK 0.61%", v: "1:2.9" },
    ],
    rr: { r0w: 19.26, mw: 11.11, r1l: 30.37, r1w: 69.63, tk1: 25.93, tk2: 62.96 },
    chart: {
      w: 316, h: 147, cw: 452, ch: 210, ob: { l: 197, t: 89.69, w: 119, h: 6.36, tl: 4, tt: -12.15 },
      rls: [{ t: 90, w: 64, d: 1399.25 }, { t: 93, w: 60, d: 1203.44 }],
      pos: [
        { t: 98.78, h: 30.31, bg: "rgba(255,59,92,.15)", bc: "rgba(255,59,92,.6)" },
        { t: 88.17, h: 10.61, bg: "rgba(255,176,32,.13)", bc: "rgba(255,176,32,.55)" },
      ],
      svg: `<rect x="284" y="96" width="28" height="5" fill="rgba(255,255,255,.10)"/><path d="M284 96.5H312M284 100.5H312" stroke="rgba(255,255,255,.55)" stroke-width="1" fill="none"/><path d="M284 88.5H315" stroke="rgba(255,176,32,.95)" stroke-dasharray="4 3" stroke-width="1" fill="none"/><path d="M284 114.5H315" stroke="rgba(255,154,168,.9)" stroke-dasharray="1 2" stroke-width="1" fill="none"/><path d="M284 129.5H315" stroke="rgb(255,59,92)" stroke-width="1" fill="none"/><path d="M214 88.5L230 76" stroke="rgba(255,176,32,.8)" stroke-width="1" fill="none"/><path d="M214 99.5L230 92" stroke="rgba(255,255,255,.7)" stroke-width="1" fill="none"/><path d="M214 114.5L220 109" stroke="rgba(255,154,168,.75)" stroke-width="1" fill="none"/><path d="M214 129.5L220 125" stroke="rgba(255,154,168,.75)" stroke-width="1" fill="none"/>`,
      mlabs: [
        { cls: "k-SL", l: 230, t: 68, k: "R1", v: "58.10" },
        { cls: "k-E", l: 230, t: 84, k: "Z", v: "57.75" },
        { cls: "k-T1", l: 220, t: 101, k: "S1", v: "57.25" },
        { cls: "k-T2", l: 220, t: 117, k: "S2", v: "56.75" },
      ],
      lp: { l: 284, t: 102.42 }, lgTop: "auto", lgBot: "15.59px", lgLeft: "27px", lgMax: "252px",
    },
  },
  {
    side: "sell", rank: "p2", hero: false, top: 846, h: 163, bridgeY: 917.5,
    sc: "255,59,92", hi: "255,154,168", hot: "255,211,220", grad: "#A3172E",
    mg: "BI", tk: "BEXQUADRA", nm: "Bexquadra Infra", pill: "BEARISH", conv: 96, pips: 5,
    pc: "−4.55%", ltp: "₹287.39", pts: "−13.71", bu: "SHORT BUILD-UP", oi: "+12.6%", dl: "−56.2", dlUnit: "K",
    stripTop: 136, infoH: 123, oneLine: true,
    strip: [
      [
        { cls: "en", k: "Z", v: "287.71–288.45" },
        { cls: "sl", k: "R1", v: "289.65" },
        { cls: "t1", k: "S1", v: "285.40" },
        { cls: "t2", k: "S2", v: "283.75" },
        { cls: "rr", k: "R:R", v: "1:2.8" },
      ],
    ],
    chart: {
      w: 312, h: 122, cw: 446, ch: 174, ob: { l: 192, t: 78.95, w: 120, h: 5.41, tl: 4, tt: -12.15 },
      rls: [{ t: 79, w: 28, d: 1356.3 }, { t: 82, w: 48, d: 1293.0 }],
      svg: `<rect x="286" y="84" width="22" height="4" fill="rgba(255,255,255,.10)"/><path d="M286 84.5H308M286 87.5H308" stroke="rgba(255,255,255,.55)" stroke-width="1" fill="none"/><path d="M286 78.5H311" stroke="rgba(255,176,32,.95)" stroke-dasharray="4 3" stroke-width="1" fill="none"/><path d="M286 100.5H311" stroke="rgba(255,154,168,.9)" stroke-dasharray="1 2" stroke-width="1" fill="none"/><path d="M286 109.5H311" stroke="rgb(255,59,92)" stroke-width="1" fill="none"/><path d="M210 78.5L222 57" stroke="rgba(255,176,32,.8)" stroke-width="1" fill="none"/><path d="M210 86.5L222 73" stroke="rgba(255,255,255,.7)" stroke-width="1" fill="none"/><path d="M210 100.5L222 89" stroke="rgba(255,154,168,.75)" stroke-width="1" fill="none"/><path d="M210 109.5L222 105" stroke="rgba(255,154,168,.75)" stroke-width="1" fill="none"/>`,
      mlabs: [
        { cls: "k-SL", l: 222, t: 49, k: "R1", v: "289.65" },
        { cls: "k-E", l: 222, t: 65, k: "Z", v: "288.10" },
        { cls: "k-T1", l: 222, t: 81, k: "S1", v: "285.40" },
        { cls: "k-T2", l: 222, t: 97, k: "S2", v: "283.75" },
      ],
      lp: { l: 286, t: 89.94 }, lgTop: "auto", lgBot: "3px", lgLeft: "6px", lgMax: "275px",
    },
  },
  {
    side: "sell", rank: "p3", hero: false, top: 1015, h: 157, bridgeY: 1083.5,
    sc: "255,59,92", hi: "255,154,168", hot: "255,211,220", grad: "#A3172E",
    mg: "KF", tk: "KAISOLDRA", nm: "Kaisoldra Holdings", pill: "BEARISH", conv: 94, pips: 5,
    pc: "−4.38%", ltp: "₹3,319.30", pts: "−151.90", bu: "SHORT BUILD-UP", oi: "+12.0%", dl: "−1.11", dlUnit: "L",
    stripTop: 109, infoH: 96,
    strip: [
      [{ cls: "en", k: "ZONE", v: "3,323.03–3,331.58" }, { cls: "sl", k: "R1", v: "3,345.15" }],
      [{ cls: "t1", k: "S1", v: "3,296.10" }, { cls: "t2", k: "S2", v: "3,277.30" }, { cls: "rr", k: "R:R", v: "1:2.8" }],
    ],
    chart: {
      w: 312, h: 95, cw: 446, ch: 136, ob: { l: 192, t: 60.6, w: 120, h: 3.95, tl: 4, tt: -12.15 },
      rls: [{ t: 61, w: 67, d: 737.6 }, { t: 63, w: 56, d: 778.8 }],
      svg: `<rect x="286" y="65" width="22" height="2" fill="rgba(255,255,255,.10)"/><path d="M286 65.5H308M286 66.5H308" stroke="rgba(255,255,255,.55)" stroke-width="1" fill="none"/><path d="M286 60.5H311" stroke="rgba(255,176,32,.95)" stroke-dasharray="4 3" stroke-width="1" fill="none"/><path d="M286 76.5H311" stroke="rgba(255,154,168,.9)" stroke-dasharray="1 2" stroke-width="1" fill="none"/><path d="M286 83.5H311" stroke="rgb(255,59,92)" stroke-width="1" fill="none"/><path d="M210 60.5L220 30" stroke="rgba(255,176,32,.8)" stroke-width="1" fill="none"/><path d="M210 66.5L220 46" stroke="rgba(255,255,255,.7)" stroke-width="1" fill="none"/><path d="M210 76.5L220 62" stroke="rgba(255,154,168,.75)" stroke-width="1" fill="none"/><path d="M210 83.5L220 78" stroke="rgba(255,154,168,.75)" stroke-width="1" fill="none"/>`,
      mlabs: [
        { cls: "k-SL", l: 220, t: 22, k: "R1", v: "3,345.15" },
        { cls: "k-E", l: 220, t: 38, k: "Z", v: "3,327.30" },
        { cls: "k-T1", l: 220, t: 54, k: "S1", v: "3,296.10" },
        { cls: "k-T2", l: 220, t: 70, k: "S2", v: "3,277.30" },
      ],
      lp: { l: 286, t: 68.63 }, lgTop: "auto", lgBot: "3px", lgLeft: "6px", lgMax: "275px",
    },
  },
];

const BULL_HERD_SEC = [
  "BANK", "BANK", "BANK", "BANK", "BANK",
  "METAL", "METAL", "METAL", "METAL", "METAL", "METAL", "METAL", "METAL", "METAL",
  "TELECOM", "TELECOM",
  "FMCG", "FMCG", "FMCG", "FMCG", "FMCG", "FMCG", "FMCG", "FMCG", "FMCG", "FMCG",
  "OIL & GAS", "OIL & GAS", "OIL & GAS", "OIL & GAS", "OIL & GAS", "OIL & GAS",
  "CHEM",
  "DEFENCE", "DEFENCE", "DEFENCE",
  "POWER", "POWER", "POWER", "POWER", "POWER", "POWER", "POWER", "POWER",
  "IT", "IT", "IT", "IT", "IT", "IT", "IT", "IT", "IT",
  "AUTO", "AUTO", "AUTO", "AUTO", "AUTO", "AUTO", "AUTO", "AUTO", "AUTO", "AUTO", "AUTO", "AUTO",
  "CEMENT", "CEMENT",
  "NBFC", "NBFC", "NBFC", "NBFC", "NBFC", "NBFC", "NBFC", "NBFC", "NBFC", "NBFC", "NBFC",
  "REALTY", "REALTY", "REALTY", "REALTY", "REALTY",
  "PHARMA", "PHARMA", "PHARMA", "PHARMA", "PHARMA", "PHARMA", "PHARMA", "PHARMA", "PHARMA",
  "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER",
  "INSURANCE", "INSURANCE", "INSURANCE",
];

const BEAR_HERD_SEC = [
  "PSU BANK", "PSU BANK", "PSU BANK", "PSU BANK", "PSU BANK",
  "CAP GOODS", "CAP GOODS", "CAP GOODS", "CAP GOODS", "CAP GOODS", "CAP GOODS", "CAP GOODS", "CAP GOODS", "CAP GOODS", "CAP GOODS",
  "CAP MKTS", "CAP MKTS", "CAP MKTS", "CAP MKTS", "CAP MKTS", "CAP MKTS", "CAP MKTS",
  "INSURANCE", "INSURANCE", "INSURANCE",
  "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER", "CONSUMER",
  "PHARMA", "PHARMA", "PHARMA", "PHARMA", "PHARMA", "PHARMA",
  "NEW-AGE", "NEW-AGE", "NEW-AGE",
  "NBFC", "NBFC", "NBFC", "NBFC", "NBFC", "NBFC",
  "AUTO", "AUTO", "AUTO", "AUTO",
  "CEMENT", "CEMENT",
  "IT", "IT",
  "POWER", "POWER",
  "BANK",
  "DEFENCE",
  "CHEM",
  "FMCG", "FMCG",
  "REALTY",
  "LOGISTICS",
  "OIL & GAS",
];

function makePlumePts(
  targetY: number,
  isTop: boolean,
  rankNum: number,
  rnd: () => number,
): Point2D[] {
  const pts: Point2D[] = [{ x: ZERO_X, y: ZERO_Y }];
  const steps = 32;
  const wSeed = rnd() * Math.PI * 2;
  const wAmp = isTop ? 14 : 22;
  const power = 0.64 + (rankNum % 5) * 0.03;
  for (let s = 1; s <= steps; s++) {
    const t = s / steps;
    const px = ZERO_X + (NOW_X - ZERO_X) * t;
    const ease = Math.pow(t, power);
    const jitter = Math.sin(t * 8.5 + wSeed) * Math.sin(t * Math.PI) * wAmp;
    const py = ZERO_Y + (targetY - ZERO_Y) * ease + jitter;
    pts.push({ x: px, y: py });
  }
  return pts;
}

function makeGateMotes(count: number, rnd: () => number): GateMoteSeed[] {
  const list: GateMoteSeed[] = [];
  for (let i = 0; i < count; i++) {
    list.push({
      lx: (4 + rnd() * 68).toFixed(2),
      ty: (5 + rnd() * 88).toFixed(2),
      dx: (16 + rnd() * 20).toFixed(1),
      dy: ((rnd() - 0.5) * 7.5).toFixed(1),
      md: (8.1 + rnd() * 6.6).toFixed(1),
      mdl: (-rnd() * 11).toFixed(2),
      mo: (0.45 + rnd() * 0.45).toFixed(2),
    });
  }
  return list;
}

let cachedSnapshot: OrderBlockSnapshot | null = null;

export function getOrderBlockSnapshot(): OrderBlockSnapshot {
  if (cachedSnapshot) return cachedSnapshot;

  const rnd = mulberry32(20261204);
  const topGateMotes = makeGateMotes(10, rnd);
  const botGateMotes = makeGateMotes(10, rnd);

  const universe: UniverseStock[] = [];

  TILES.forEach((t) => {
    const isBu = t.side === "bu";
    const rNum = parseInt(t.rk, 10);
    const gateY = isBu
      ? 104 + ((rNum - 1) / 19) * 99.8
      : 1052.19 + ((rNum - 1) / 19) * 99.8;
    const endX = t.x;
    const endY = t.y + t.h / 2;
    const cp1x = GATE_X + (endX - GATE_X) * 0.42;
    const cp2x = GATE_X + (endX - GATE_X) * 0.62;
    const ticketMatch = TICKETS.find((tk) => tk.tk === t.tk);
    universe.push({
      ...t,
      rankNum: rNum,
      isTop: true,
      ptsStr: t.pts,
      nowY: gateY,
      ptsPath: makePlumePts(gateY, true, rNum, rnd),
      lens: {
        sx: GATE_X,
        sy: gateY,
        cp1x,
        cp1y: gateY,
        cp2x,
        cp2y: endY,
        ex: endX,
        ey: endY,
      },
      ticketEnd: ticketMatch ? { x: 1368, y: ticketMatch.bridgeY } : null,
      crestX: isBu ? 610 - rNum * 12 : 28 + rNum * 11,
      crestY: isBu ? 42 - (21 - rNum) * 1.4 : 64 + (21 - rNum) * 0.6,
    });
  });

  // 100 Bullish herd stocks (ranks 21..120)
  for (let i = 0; i < 100; i++) {
    const sec = BULL_HERD_SEC[i % BULL_HERD_SEC.length];
    const frac = (i + 1) / 101;
    const nowY = 212 + Math.pow(frac, 0.92) * (ZERO_Y - 222);
    const pcVal = Math.max(0.05, 2.22 - frac * 2.17);
    const isVazen = i === 1;
    const isVasol = i === 68;
    const tk = isVazen
      ? "VAZEN"
      : isVasol
        ? "VASOLPRA"
        : `${sec.slice(0, 3).replace(/\W/g, "")}${21 + i}`;
    const nm = isVazen
      ? "Vazen Bank"
      : isVasol
        ? "Vasolpra Finance"
        : `${sec} Stock #${21 + i}`;
    const pc = isVazen
      ? "+1.39%"
      : isVasol
        ? "+0.94%"
        : `+${pcVal.toFixed(2)}%`;
    const ltp = (320 + ((i * 73) % 1800) + rnd()).toFixed(2);
    universe.push({
      side: "bu",
      rk: String(21 + i),
      rankNum: 21 + i,
      tk,
      nm,
      sec,
      pc,
      v: pcVal,
      ltp: `₹${ltp}`,
      ptsStr: `+${((parseFloat(ltp) * pcVal) / 100).toFixed(2)}`,
      oi: `+${(2.1 + rnd() * 6).toFixed(1)}%`,
      bu: "LONG BUILD-UP",
      dl: `+${(5 + rnd() * 35).toFixed(1)}K`,
      isTop: false,
      nowY,
      ptsPath: makePlumePts(nowY, false, 21 + i, rnd),
      lens: null,
      ticketEnd: null,
      crestX: 322 + (1 - frac) * 200,
      crestY: 44 - (1 - frac) * 18,
    });
  }

  // 70 Bearish herd stocks (ranks 21..90)
  for (let i = 0; i < 70; i++) {
    const sec = BEAR_HERD_SEC[i % BEAR_HERD_SEC.length];
    const frac = (i + 1) / 71;
    const nowY =
      ZERO_Y + 14 + (1 - Math.pow(frac, 0.92)) * (1042 - ZERO_Y - 14);
    const pcVal = -Math.max(0.04, 1.98 - frac * 1.94);
    const isIxq = i === 6;
    const tk = isIxq
      ? "IXQUAUM"
      : `${sec.slice(0, 3).replace(/\W/g, "")}D${21 + i}`;
    const nm = isIxq ? "Ixquaum PSU Bank" : `${sec} Stock #${21 + i}`;
    const pc = isIxq ? "−1.73%" : `−${Math.abs(pcVal).toFixed(2)}%`;
    const ltp = (180 + ((i * 61) % 1400) + rnd()).toFixed(2);
    universe.push({
      side: "be",
      rk: String(21 + i),
      rankNum: 21 + i,
      tk,
      nm,
      sec,
      pc,
      v: pcVal,
      ltp: `₹${ltp}`,
      ptsStr: `−${((parseFloat(ltp) * Math.abs(pcVal)) / 100).toFixed(2)}`,
      oi: `+${(1.8 + rnd() * 5.5).toFixed(1)}%`,
      bu: "SHORT BUILD-UP",
      dl: `−${(4 + rnd() * 32).toFixed(1)}K`,
      isTop: false,
      nowY,
      ptsPath: makePlumePts(nowY, false, 21 + i, rnd),
      lens: null,
      ticketEnd: null,
      crestX: 110 + frac * 180,
      crestY: 50 + (1 - frac) * 15,
    });
  }

  const searchItems: SearchStockItem[] = [
    ...TILES.map((t) => ({
      tk: t.tk,
      nm: t.nm,
      sec: t.sec,
      pc: t.pc,
      side: t.side,
      status: t.pk
        ? `${t.side === "bu" ? "BULLISH" : "BEARISH"} #${parseInt(t.rk, 10)}`
        : `CONTENDER #${parseInt(t.rk, 10)}`,
      pk: Boolean(t.pk),
    })),
    ...EXTRA_STOCKS,
    ...universe
      .filter(
        (u) => !u.isTop && u.tk !== "VAZEN" && u.tk !== "VASOLPRA",
      )
      .map((u) => ({
        tk: u.tk,
        nm: u.nm,
        sec: u.sec,
        pc: u.pc,
        side: u.side,
        status: "HERD",
        pk: false,
      })),
  ];

  cachedSnapshot = {
    sectors: SECTORS,
    tiles: TILES,
    tickets: TICKETS,
    universe,
    searchItems,
    bullishCount: 120,
    bearishCount: 90,
    leadingSector: { s: "BANK", pc: "+1.79%" },
    topGateMotes,
    botGateMotes,
  };

  return cachedSnapshot;
}
