import { mergeProps } from "@base-ui/react/merge-props"
import { useRender } from "@base-ui/react/use-render"
import { cva, type VariantProps } from "class-variance-authority"
import { cn } from "cn"

const badgeVariants = cva(
  "group/badge inline-flex h-5 w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-4xl border border-transparent px-2 py-0.5 text-xs font-medium whitespace-nowrap transition-all focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 has-data-[icon=inline-end]:pr-1.5 has-data-[icon=inline-start]:pl-1.5 aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 [&>svg]:pointer-events-none [&>svg]:size-3!",
  {
    variants: {
      variant: {
        default: "bg-primary text-primary-foreground [a]:hover:bg-primary/80",
        secondary:
          "bg-secondary text-secondary-foreground [a]:hover:bg-secondary/80",
        destructive:
          "bg-destructive/10 text-destructive focus-visible:ring-destructive/20 dark:bg-destructive/20 dark:focus-visible:ring-destructive/40 [a]:hover:bg-destructive/20",
        outline:
          "border-border text-foreground [a]:hover:bg-muted [a]:hover:text-muted-foreground",
        ghost:
          "hover:bg-muted hover:text-muted-foreground dark:hover:bg-muted/50",
        link: "text-primary underline-offset-4 hover:underline",
        success:
          "border-[#BCE0B6] dark:border-[#2B472F] bg-[#D6ECD2] dark:bg-[#192C1C] text-[#122214] dark:text-[#D6ECD2]",
        info:
          "border-[#C7D2FE] dark:border-[#31345E] bg-[#E0E7FF] dark:bg-[#1E1F38] text-[#1E1B4B] dark:text-[#C7D2FE]",
        warning:
          "border-[#F5DA73] dark:border-[#4C401E] bg-[#FDECA6] dark:bg-[#2E2712] text-[#241C06] dark:text-[#FDECA6]",
        risk:
          "border-[#FECACA] dark:border-[#521E22] bg-[#FEE2E2] dark:bg-[#2B1214] text-[#7F1D1D] dark:text-[#FCA5A5]",
        cyan:
          "border-[#A3DDF0] dark:border-[#1E3F52] bg-[#C0EBF7] dark:bg-[#122834] text-[#0A222E] dark:text-[#C0EBF7]",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  }
)

function Badge({
  className,
  variant = "default",
  render,
  ...props
}: useRender.ComponentProps<"span"> & VariantProps<typeof badgeVariants>) {
  return useRender({
    defaultTagName: "span",
    props: mergeProps<"span">(
      {
        className: cn(badgeVariants({ variant }), className),
      },
      props
    ),
    render,
    state: {
      slot: "badge",
      variant,
    },
  })
}

export { Badge, badgeVariants }
