// What every host answers at `/`: herald's page, its policy and its mark's link (ADR-0141).
export const FRONT = { status: 200, type: "text/html; charset=utf-8", policy: true, icon: true };

export async function front(response) {
  const page = await response.text();
  return {
    status: response.status,
    type: response.headers.get("content-type"),
    policy: (response.headers.get("content-security-policy") ?? "").startsWith("default-src 'none'; style-src 'sha256-"),
    icon: page.includes('<link rel="icon" type="image/png" href="/herald/mark.png">'),
  };
}
