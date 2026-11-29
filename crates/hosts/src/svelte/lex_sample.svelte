<!-- A card that greets whoever opens it. -->
<section class="card">
  <h1 title="A greeting for the reader">Hello, {name}! Welcome back.</h1>
  {#if count > 0}
    <p>You have {count} new messages waiting.</p>
  {:else}
    <p>Nothing new since your last visit.</p>
  {/if}
  <img src="/avatar.png" alt="The reader's picture" />
  <code>npm run dev</code>
</section>
