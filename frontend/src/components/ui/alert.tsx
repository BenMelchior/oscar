import * as React from "react"
import { cva, type VariantProps } from "class-variance-authority"

import { cn } from "@/lib/utils"

const alertVariants = cva("w-full rounded-xl border px-4 py-3 text-sm", {
  variants: {
    // Same text colors as the tinted badges: *-foreground is meant for solid fills.
    variant: {
      default: "border-border bg-card text-card-foreground",
      destructive: "border-destructive/40 bg-destructive/15 text-red-800 dark:text-red-300",
      success: "border-success/40 bg-success/15 text-emerald-800 dark:text-emerald-300",
      warning: "border-warning/40 bg-warning/20 text-amber-900 dark:text-amber-200",
      info: "border-info/40 bg-info/15 text-blue-800 dark:text-blue-300",
    },
  },
  defaultVariants: {
    variant: "default",
  },
})

export interface AlertProps
  extends React.HTMLAttributes<HTMLDivElement>,
    VariantProps<typeof alertVariants> {}

function Alert({ className, variant, ...props }: AlertProps) {
  return <div role="alert" className={cn(alertVariants({ variant, className }))} {...props} />
}

export { Alert }
