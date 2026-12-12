import { NextRequest, NextResponse } from "next/server";
import { getOrdersSnapshot } from "@/data/mock-orders";

export async function GET(request: NextRequest) {
  const start = performance.now();
  const delayParam = request.nextUrl.searchParams.get("delay");
  const delayMs = delayParam ? Math.min(Math.max(Number(delayParam), 0), 2000) : 0;

  if (delayMs > 0) {
    await new Promise((resolve) => setTimeout(resolve, delayMs));
  }

  const snapshot = getOrdersSnapshot();
  const duration = Math.round((performance.now() - start) * 10) / 10;

  return NextResponse.json(snapshot, {
    headers: {
      "Cache-Control": "no-store",
      "Server-Timing": `orders;dur=${duration}`,
    },
  });
}
