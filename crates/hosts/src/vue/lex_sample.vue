<template>
  <!-- A card that greets whoever opens it. -->
  <section class="card" :title="heading">
    <h1 title="A greeting for the reader">Hello, {{ name }}! Welcome back.</h1>
    <p v-if="count > 0">You have {{ count }} new messages waiting.</p>
    <img src="/avatar.png" alt="The reader's picture" />
    <code>npm run serve</code>
  </section>
</template>
