import * as React from "react"
import { cva, type VariantProps } from "class-variance-authority"

import { cn } from "@/lib/utils"

const badgeVariants = cva(
  "inline-flex items-center rounded-full border px-2.5 py-0.5 text-xs font-medium transition-colors",
  {
    variants: {
      // Tinted variants take a dark shade of their color as text (light shade in dark mode):
      // the *-foreground tokens are meant for solid fills and vanish on a 15% tint.
      variant: {
        default: "border-transparent bg-primary/15 text-blue-800 dark:text-blue-300",
        secondary: "border-info/40 bg-info/15 text-blue-800 dark:text-blue-300",
        destructive: "border-destructive/40 bg-destructive/15 text-red-800 dark:text-red-300",
        success: "border-success/40 bg-success/15 text-emerald-800 dark:text-emerald-300",
        warning: "border-warning/40 bg-warning/20 text-amber-900 dark:text-amber-200",
        info: "border-info/40 bg-info/15 text-blue-800 dark:text-blue-300",
        outline: "border-border text-foreground",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  }
)

export interface BadgeProps
  extends React.HTMLAttributes<HTMLDivElement>,
    VariantProps<typeof badgeVariants> {}

function Badge({ className, variant, ...props }: BadgeProps) {
  return <div className={cn(badgeVariants({ variant, className }))} {...props} />
}

export { Badge, badgeVariants }
