// A single declaration can own several rows, including a trailing comment.
module transfer;
  logic arb_valid, arb_ready,
  read_valid, read_ready, // read channel
  write_valid, write_ready;
  wire [W-1:0] first [N], second [N],
      last [N];
  logic a=0, b=1,
      c=2;

  logic foo,
        bar; // first line
             // continuation
  logic flag;

  // A hand-aligned table can opt out as a whole.
  (* astli_fmt_skip *)
  logic first_q,   first_d,
        a_q,       a_d,
        valid_q,   valid_d;
endmodule
