{{-- The page that welcomes a person back, which the author documents here. --}}
@extends('layouts.app')
@section('title', 'Welcome back to the dashboard')
@section('content')
  <h1 title="A greeting for {{ $user->name }}">Welcome back, {{ $user->name }}</h1>
  @if ($user->isAdmin())
    <p>You manage {{ count($teams) }} teams. Write to admin@example.com for help.</p>
  @endif
  @foreach ($items as $item)
    <li>{!! $item->label !!} — {{ __('Nothing to show here') }}</li>
  @endforeach
  @verbatim
    <div>{{ framework.binding }}</div>
  @endverbatim
  @php
    $greeting = "Hello there, friend";
  @endphp
  <?php $farewell = 'Goodbye for now'; ?>
  @csrf
@endsection
