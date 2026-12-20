-- 峨嵋接引弟子 模板 峨嵋锦衣尼
-- By: Dan_Deng(2003-10-28) 由人物对话修改而来
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Nga My Cẩm Y Ni"

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 4 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyuemei","Ngươi đã là đệ tử của bổn phái, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "emei") then
		Say("Tiểu sư muội lại xuống núi chơi à? Có cần ta đưa về núi không?",4,"Lại làm phiền tỷ tỷ nữa rồi!/return_yes", "Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Không cần đâu! Đa tạ Sư tỷ /no")
--		Say("峨嵋锦衣尼：不好意思，因为有些人的任务状态不正确，我们正在重新为门下弟子进行检查。你要检查你的任务状态吗？如果你认为你的状态是正确的就不必检查了。",2,"检查/em_check_yes","不用了/em_check_no")
	elseif (player_Faction == "cuiyan") then				
		Talk(1,"","Quý phái danh chấn Vân Nam. Trước giờ chưa cùng bổn phái qua lại. Không biết có gì chỉ giáo! ")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Ngươi là người của Thục Nam Đường Môn? Bổn môn là danh môn chánh phái, trước giờ không qua lại với những người có tư tưởng không chính thống")
	elseif (player_Faction == "wudu") then
		Talk(1,"","Bọn tà ma ngoại đạo các ngươi!  Ai ai cũng muốn tiêu diệt! ")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Quý bang bang chủ Dương Anh là một bậc nữ trung hào kiệt!  Bần ni từ lâu ngưỡng mộ!  Mong sẽ có ngày diện kiến! ")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","A di đà phật!  Thì ra là hòa thượng  Thiếu lâm, không biết Huyền Nhân đại sư gần đây có khỏe không?")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Võ đang hiệp nghĩa, danh chấn thiên hạ. Đạo Nhất Chân Nhân của quý phái và chưởng môn của bổn phái giao tình thâm sâu. Hai phái chúng ta có thể nói là  anh em một nhà ")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Tệ phái và quý phái chưa hề qua lại, không biết có gì chỉ giáo!?")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Các ngươi phụ thuộc Kim quốc, luôn dòm ngó giang sơn  Đại tống ta. Võ lâm chính phái chúng ta và các ngươi thề không đội trời chung! ")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Quý bang người đông thế mạnh, hào khí xung thiên, bổn giáo rất vui được kết giao với những bằng hữu như vậy! ")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện!  Bần ni vô cùng bội phục! ")
	else						-- 只要不属于10个门派，不再单独检测“无门派”
		UTask_em = nt_getTask(1)
		if ((UTask_em > 5*256) and (UTask_em < 10*256)) then		-- 入门任务中
			Talk(1,"","Muội đã tiếp nhận nhiệm vụ nhập môn với  Diệp Băng Hân nhưng vẫn chưa hoàn thành. Trước tiên hãy thông qua cuộc khảo nghiệm Trà Cầm Thư, sau đó  lên dốc Toàn Thiên Phá lấy Bạch Ngọc Như ý! ")
		elseif (UTask_em >= 70*256) and (player_Faction ~= "emei") then					--已经出师
			Say("Thì ra là Sư tỷ, dạo này có khỏe không?",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(1,"select","Trong thiên hạ các môn phái do nữ nhi sáng lập thì bổn môn đứng đầu!  Đệ tử bổn môn không những võ nghệ cao cường, cầm kỳ thi họa đều tinh thông!  Ai nói giang hồ là thế giới của nam nhân thì cứ nhìn bổn phái mà làm gương")
		end
	end
end;

function select()
	UTask_em = nt_getTask(1)
	UTask_cy = nt_getTask(6)
	if ((UTask_cy > 5*256) and (UTask_cy < 10*256)) then		-- 已接了翠烟入门任务
		Talk(1,"","Cô ngươi này vốn là muốn gia nhập Thúy Yên môn! Mỗi người có chí hướng riêng của mình! Ta cũng không miễn cưỡng! ")
	elseif (GetSeries() == 2) and (GetCamp() == 0) and (UTask_cy < 5*256) and (UTask_em < 5*256) then		--水系、未入翠烟峨嵋
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Gia nhập Nga My phái, chúng ta sẽ là tỷ muội 1 nhà!  Họa phúc cùng hưởng! ", 3, "Gia nhập Nga Mi phái/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Say("Trước tiên muội hãy luyện tập lại căn bản, đạt đến <color=Red>cấp 10<color> chúng ta sẽ là tỷ muội 1 nhà! ", 0)		
		end
	end		-- 不是水系的就不再多说话了。
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(13,13)		  			--设置重生点
	nt_setTask(1, 10*256)				-- 直接入门
	SetFaction("emei")       			--玩家加入峨嵋派
	SetCamp(1)
	SetCurCamp(1)
	SetRank(13)
	nt_setTask(137,61)
	SetLastFactionNumber(4)
-- 直接处理流程
--	nt_setTask(1,80*256)
--	SetRank(63)
--	Msg2Player("欢迎你加入峨嵋派，测试中直接学会本门所有技能。")
	add_em(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn gia nhập Nga Mi phái, trở thành Bố Y Ni. Học được Nhất Diệp Tri Thu, Phiêu Tuyết Xuyên Vân")
	AddNote("gia nhập Nga Mi Phái, trở thành Bố Y Ni")
	Msg2Faction("emei",GetName().."từ hôm nay gia nhập Nga Mi phái. Xin bái kiến các vị sư tỷ. Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(13, 1898, 4978)			--把玩家传送到门派入口

end;

function return_yes()
	NewWorld(13, 1898, 4978)			--把玩家传送到门派入口
end;

function em_check_yes()
	if (GetSeries() ~= 2) then
		Talk(1,"","Ngũ hành của ngươi khác với bọn ta!  Đến đây làm gì? Hãy lên diễn đàn học hỏi thêm!")
	elseif (HaveMagic(91) >= 0) then		-- 做完了50级任务,佛光普照
		nt_setTask(1,60*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể đi nhận nhiệm vụ xuất sư.")
	elseif (HaveMagic(88) >= 0) then		-- 做完了40级任务,不灭不绝
		nt_setTask(1,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(85) >= 0) then		-- 做完了30级任务,一叶知秋
		nt_setTask(1,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(82) >= 0) then		-- 做完了20级任务,四象同归
		nt_setTask(1,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(77) >= 0) then		-- 做完了10级任务,峨眉剑法
		nt_setTask(1,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(1,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end;

function em_check_no()
	Say("Tiểu sư muội lại xuống núi chơi à? Có cần ta đưa về núi không?",2,"Lại làm phiền tỷ tỷ nữa rồi!/return_yes","Không cần đâu! Đa tạ Sư tỷ /return_no")
end

function Uworld1000_jiaoyuemei()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Nga Mi bảo bạn đã là đệ tử của môn phái, có thể trực tiếp gặp Long Ngũ nói chuyện.")
end

function no()
end;
