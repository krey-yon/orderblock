import { NextResponse } from "next/server";
import { getOrderBlockSnapshot } from "@/data/orderblock-universe";

export async function GET() {
  const snapshot = getOrderBlockSnapshot();
  return NextResponse.json(snapshot, {
    headers: {
      "Cache-Control": "no-store",
    },
  });
}
