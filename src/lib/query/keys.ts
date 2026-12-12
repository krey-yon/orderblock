export const orderKeys = {
  all: ["orders"] as const,
  list: () => [...orderKeys.all, "list"] as const,
  details: () => [...orderKeys.all, "detail"] as const,
  detail: (id: string) => [...orderKeys.details(), id] as const,
};

export const orderblockKeys = {
  all: ["orderblock"] as const,
  snapshot: () => [...orderblockKeys.all, "snapshot"] as const,
};
