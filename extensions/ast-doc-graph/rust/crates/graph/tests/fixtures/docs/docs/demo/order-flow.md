@doc capability order-flow
  repo: shop
  role: core
  description: "Cart validation and order persistence for the demo storefront"
  sources: [src/orders/**, src/cart/**]
  keywords: [orders, checkout, pricing]

Prose above a block never reaches the extractor, and neither does prose below.

@responsibilities
  - "Owns cart validation and the order record"
    id: order-flow-o-abc12

@contract
  - rule: "A cart is validated before it is priced"
    id: order-flow-r-a1b2c
    evidence: "validateCart; priceCart, OrderService.save"
    detail ::
      The rule reads the cart's lines, then the pricing engine's totals.
      A retried call keeps the first answer.
  - rule: "A cart is validated before it is priced"
    evidence: "validateCart at src/orders/flow.ts"
  - rule: "Totals are rounded once at the end"
    evidence: "roundTotal (roundTotal, cart.items.reduce)"
    anti: "roundTotal called per line"
    good: "roundTotal called once"

@pitfalls
  - id: order-flow-p1
    summary: "A retried checkout can persist the same cart twice"
    class: bug
    severity: high
    trigger: "A client retries POST /orders after a timeout"
    consequence ::
      Two order rows land for one cart, and the second one re-prices
      an already priced cart.
    evidence: "OrderService.save"
  - id: order-flow-p2
    summary: "A huge total re-enters the pricing loop"
    class: gotcha
    severity: medium
    trigger: "A total above the rounding bound"
    consequence: "The pricing recursion runs once more"
    evidence: "priceCart"
