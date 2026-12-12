import { NextRequest, NextResponse } from "next/server";
import {
  getOrderDetailSnapshot,
  updateOrderStatusInStore,
} from "@/data/mock-orders";
import type { OrderStatus } from "@/types/order";

const VALID_STATUSES: ReadonlySet<OrderStatus> = new Set([
  "OPEN",
  "PARTIAL",
  "FILLED",
  "CANCELLED",
]);

export async function GET(
  request: NextRequest,
  context: { params: Promise<{ id: string }> },
) {
  const { id } = await context.params;
  const delayParam = request.nextUrl.searchParams.get("delay");
  const delayMs = delayParam ? Math.min(Math.max(Number(delayParam), 0), 1500) : 60;

  if (delayMs > 0) {
    await new Promise((resolve) => setTimeout(resolve, delayMs));
  }

  const detail = getOrderDetailSnapshot(id);
  if (!detail) {
    return NextResponse.json({ error: `Order ${id} not found` }, { status: 404 });
  }

  return NextResponse.json(detail, {
    headers: { "Cache-Control": "no-store" },
  });
}

export async function PATCH(
  request: NextRequest,
  context: { params: Promise<{ id: string }> },
) {
  const { id } = await context.params;
  const shouldFail = request.nextUrl.searchParams.get("fail") === "1";

  // Simulate realistic network round-trip so optimistic UI and rollback are visible
  await new Promise((resolve) => setTimeout(resolve, 260));

  if (shouldFail) {
    return NextResponse.json(
      { error: "Simulated execution venue rejection (rollback triggered)" },
      { status: 503 },
    );
  }

  let body: { status?: unknown };
  try {
    body = (await request.json()) as { status?: unknown };
  } catch {
    return NextResponse.json({ error: "Invalid JSON body" }, { status: 400 });
  }

  if (
    typeof body.status !== "string" ||
    !VALID_STATUSES.has(body.status as OrderStatus)
  ) {
    return NextResponse.json({ error: "Invalid order status" }, { status: 400 });
  }

  const updated = updateOrderStatusInStore(id, body.status as OrderStatus);
  if (!updated) {
    return NextResponse.json({ error: `Order ${id} not found` }, { status: 404 });
  }

  return NextResponse.json({ order: updated });
}
