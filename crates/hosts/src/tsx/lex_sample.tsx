/** A card that greets the person looking at it. */
import { useState } from "react";

// What the card shows.
type CardProps = { title: string; subtitle?: string };

export function Card({ title, subtitle }: CardProps) {
  const [open, setOpen] = useState<boolean>(false);
  const label = open ? "Hide the details" : "Show the details";
  return (
    <section className="card" aria-label="A greeting card">
      <h2>{title}</h2>
      {subtitle && <p>Some words about {subtitle} for readers</p>}
      <Segmented<Choice>
        // A comment between attributes, with an apostrophe's quote.
        value={choice}
        onChange={(picked) => setOpen(picked === "open")}
      />
      <button type="button" onClick={() => setOpen(!open)}>
        {label}
      </button>
      <>A fragment&apos;s text</>
    </section>
  );
}
