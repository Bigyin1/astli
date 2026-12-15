// A single tab-indented process forms a region of its own.
(* astli_fmt_regions *)
module register_bank;
  //------- Registers
	always_ff @(posedge clk_i or negedge rst_ni) begin
		if (!rst_ni) begin
			state_q<='0;
		end else begin
			state_q<=state_d;
		end
	end
  //___________//
  logic outside;
endmodule

// The module end closes a manually indented single-statement process.
module last_process;
	// Capture
		always_ff @(posedge clk_i) state_q<=state_d;
endmodule

// Marked headings group declarations even when processes can fold by indentation.
module marked_process;
  // > Registers
  always_ff @(posedge clk_i) begin
    state_q <= state_d;
  end
endmodule
