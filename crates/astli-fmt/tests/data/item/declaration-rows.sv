// A single declaration can own several rows, including a trailing comment.
module transfer;
  logic arb_valid, arb_ready,
  read_valid, read_ready, // read channel
  write_valid, write_ready;
  wire [W-1:0] first [N], second [N],
      last [N];
  logic a=0, b=1,
      c=2;
endmodule
