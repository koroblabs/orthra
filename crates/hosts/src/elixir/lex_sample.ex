defmodule Greet do
  @moduledoc """
  The module doc, with `code`.

      iex> Greet.greet("x")
  """
  # A comment.
  @doc "Short doc."
  @typedoc "A type doc."
  @spec greet(String.t()) :: String.t()
  def greet(name, opts \\ []) when is_binary(name) do
    msg = "Hello #{name}\n"
    chars = 'a charlist'
    ~s(text here) <> ~S(raw text) <> ~r/regex here/ <> ~w(some words) <> msg
    heredoc = """
    A heredoc with #{name} inside.
    """
    foo(opts, name)
  end

  defp hidden(a, {b, c}), do: a
  defmacro mac(x), do: x
  def unquoted, do: msg
end
